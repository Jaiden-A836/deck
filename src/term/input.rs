//! Keyboard and mouse editing. Mutations go through the editor so undo stays coherent.

use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::assets::load_file;
use crate::geom::{apply_handle, Handle};
use crate::io::{self, session};
use crate::term::app::{App, Mode, PromptKind, PropAction, Tool};
use crate::term::view::{self, contains};

pub fn on_event(app: &mut App, event: Event) {
    match event {
        Event::Key(key) if key.kind != KeyEventKind::Release => on_key(app, key),
        Event::Mouse(mouse) => on_mouse(app, mouse),
        Event::Paste(text) => {
            if let Mode::Text { id, cursor } = app.mode.clone() {
                let mut cursor = cursor;
                insert_text(app, id, &mut cursor, &text);
            }
        }
        Event::Resize(_, _) => app.images.clear(),
        _ => {}
    }
}

fn on_key(app: &mut App, key: KeyEvent) {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.quit = true;
        return;
    }
    match &app.mode.clone() {
        Mode::Help => {
            app.mode = Mode::Normal;
        }
        Mode::Prompt { kind, buffer } => on_prompt_key(app, kind.clone(), buffer.clone(), key),
        Mode::Present { index } => on_present_key(app, *index, key),
        Mode::Text { id, cursor } => on_text_key(app, *id, *cursor, key),
        Mode::Normal => on_normal_key(app, key),
    }
}

fn on_prompt_key(app: &mut App, kind: PromptKind, mut buffer: String, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => app.mode = Mode::Normal,
        KeyCode::Enter => {
            app.mode = Mode::Normal;
            let path = io::expand_path(&buffer);
            if let Err(error) = finish_prompt(app, &kind, &path) {
                app.status = error.to_string();
            }
        }
        KeyCode::Backspace => {
            buffer.pop();
            app.mode = Mode::Prompt { kind, buffer };
        }
        KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            buffer.push(ch);
            app.mode = Mode::Prompt { kind, buffer };
        }
        _ => {}
    }
}

fn finish_prompt(app: &mut App, kind: &PromptKind, path: &std::path::Path) -> crate::Result<()> {
    match kind {
        PromptKind::Open => {
            let _ = session::autosave(&app.editor);
            app.editor = session::open(Some(path))?;
            app.images.clear();
            app.status = if app.editor.recovered {
                "Recovered autosave".into()
            } else {
                "Opened".into()
            };
        }
        PromptKind::Save => {
            session::save(&mut app.editor, path)?;
            app.status = "Saved".into();
        }
        PromptKind::Image => {
            let id = 0;
            let mut asset = load_file(path, id)?;
            asset.meta.id = 0;
            app.editor.add_image(asset);
            app.images.clear();
            app.status = "Image added".into();
        }
        PromptKind::Media => {
            if !path.is_file() {
                return Err(crate::error::Error::Format(format!(
                    "media file not found: {}",
                    path.display()
                )));
            }
            app.editor.add_media(path);
            app.status = "Media linked".into();
        }
        PromptKind::Export => export_path(app, path)?,
    }
    Ok(())
}

fn export_path(app: &mut App, path: &std::path::Path) -> crate::Result<()> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => {
            session::export_pdf(&app.editor.project, &app.editor.assets, path)?;
            app.status = "Exported PDF".into();
        }
        "pptx" => {
            session::export_pptx(&app.editor.project, &app.editor.assets, path)?;
            app.status = "Exported PowerPoint".into();
        }
        "ics" => {
            session::export_ics(&app.editor.project, path)?;
            app.status = "Exported calendar".into();
        }
        "svg" => {
            let dir = path.parent().unwrap_or(path);
            session::export_slides(&app.editor.project, &app.editor.assets, dir, true)?;
            app.status = "Exported SVG".into();
        }
        "png" => {
            let png = crate::io::raster::slide_png(
                &app.editor.project,
                &app.editor.assets,
                app.editor.current(),
                1920,
                1080,
            )?;
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::write(path, png)?;
            app.status = "Exported PNG".into();
        }
        _ => {
            session::export_slides(&app.editor.project, &app.editor.assets, path, false)?;
            app.status = "Exported PNG slides".into();
        }
    }
    Ok(())
}

fn on_present_key(app: &mut App, index: usize, key: KeyEvent) {
    let len = app.editor.slide_count();
    let mut show = crate::slideshow::Slideshow::start(index, len);
    let Some(show) = show.as_mut() else {
        app.mode = Mode::Normal;
        return;
    };
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => {
            app.editor.select_slide(show.index());
            app.mode = Mode::Normal;
        }
        KeyCode::Right
        | KeyCode::Down
        | KeyCode::PageDown
        | KeyCode::Char(' ')
        | KeyCode::Char('l') => {
            if !show.advance() {
                app.status = "Last slide".into();
            }
            app.mode = Mode::Present {
                index: show.index(),
            };
        }
        KeyCode::Left | KeyCode::Up | KeyCode::PageUp | KeyCode::Backspace | KeyCode::Char('h') => {
            if !show.back() {
                app.status = "First slide".into();
            }
            app.mode = Mode::Present {
                index: show.index(),
            };
        }
        KeyCode::Home => app.mode = Mode::Present { index: 0 },
        KeyCode::End => {
            app.mode = Mode::Present {
                index: len.saturating_sub(1),
            }
        }
        _ => {}
    }
}

fn on_text_key(app: &mut App, id: u64, mut cursor: usize, key: KeyEvent) {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Char('s') => {
                save(app);
                return;
            }
            KeyCode::Char('z') => {
                app.editor.undo();
                app.mode = Mode::Normal;
                return;
            }
            _ => {}
        }
    }
    match key.code {
        KeyCode::Esc => app.mode = Mode::Normal,
        KeyCode::Enter => insert_text(app, id, &mut cursor, "\n"),
        KeyCode::Backspace => {
            let Some(text) = text_of(&app.editor, id).map(str::to_owned) else {
                return;
            };
            if cursor == 0 || cursor > text.len() {
                return;
            }
            let start = prev_char(&text, cursor);
            let mut next = text;
            next.replace_range(start..cursor, "");
            app.editor.set_text(id, next);
            app.mode = Mode::Text { id, cursor: start };
        }
        KeyCode::Left => {
            if let Some(text) = text_of(&app.editor, id) {
                cursor = prev_char(text, cursor);
                app.mode = Mode::Text { id, cursor };
            }
        }
        KeyCode::Right => {
            if let Some(text) = text_of(&app.editor, id) {
                cursor = next_char(text, cursor).min(text.len());
                app.mode = Mode::Text { id, cursor };
            }
        }
        KeyCode::Home => app.mode = Mode::Text { id, cursor: 0 },
        KeyCode::End => {
            if let Some(text) = text_of(&app.editor, id) {
                app.mode = Mode::Text {
                    id,
                    cursor: text.len(),
                };
            }
        }
        KeyCode::Char(ch) => insert_text(app, id, &mut cursor, &ch.to_string()),
        _ => {}
    }
}

fn insert_text(app: &mut App, id: u64, cursor: &mut usize, extra: &str) {
    let Some(current) = text_of(&app.editor, id).map(str::to_owned) else {
        return;
    };
    let at = (*cursor).min(current.len());
    let mut text = current;
    text.insert_str(at, extra);
    *cursor = at + extra.len();
    app.editor.set_text(id, text);
    app.mode = Mode::Text {
        id,
        cursor: *cursor,
    };
}

fn text_of(editor: &crate::editor::Editor, id: u64) -> Option<&str> {
    editor
        .current()
        .element(id)
        .and_then(|element| element.text_content())
}

fn prev_char(text: &str, cursor: usize) -> usize {
    text.char_indices()
        .take_while(|(index, _)| *index < cursor)
        .last()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_char(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .chars()
        .next()
        .map(|ch| cursor + ch.len_utf8())
        .unwrap_or(cursor)
}

fn on_normal_key(app: &mut App, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let step = if shift { 0.05 } else { 0.01 };
    match key.code {
        KeyCode::Char('q') if !ctrl => app.quit = true,
        KeyCode::Char('?') => app.mode = Mode::Help,
        KeyCode::Char('s') if ctrl => save(app),
        KeyCode::Char('o') if ctrl => prompt(app, PromptKind::Open),
        KeyCode::Char('e') if ctrl => prompt(app, PromptKind::Export),
        KeyCode::Char('z') if ctrl => {
            if app.editor.undo() {
                app.images.clear();
                app.status = "Undo".into();
            }
        }
        KeyCode::Char('y') if ctrl => {
            if app.editor.redo() {
                app.images.clear();
                app.status = "Redo".into();
            }
        }
        KeyCode::Char('n') if ctrl => app.editor.add_slide(),
        KeyCode::Char('d') if ctrl => app.editor.duplicate_slide(),
        KeyCode::Char('d') if !ctrl => {
            app.editor.duplicate_selected();
        }
        KeyCode::F(5) | KeyCode::Char('p') if !ctrl => start_present(app),
        KeyCode::Char('t') => {
            let id = app.editor.add_text();
            begin_text(app, id);
        }
        KeyCode::Char('s') => {
            let kind = app.shape_kind;
            app.editor.add_shape(kind);
            app.shape_kind = kind.next();
        }
        KeyCode::Char('i') if ctrl => app.editor.toggle_italic(),
        KeyCode::Char('i') => prompt(app, PromptKind::Image),
        KeyCode::Char('u') => prompt(app, PromptKind::Media),
        KeyCode::Char('c') => {
            app.crop_mode = !app.crop_mode;
            app.status = if app.crop_mode {
                "Drag an image to crop it".into()
            } else {
                "Crop off".into()
            };
        }
        KeyCode::Char('l') => app.editor.cycle_layout(),
        KeyCode::Char('m') => {
            app.editor.cycle_theme();
            app.status = app.editor.theme().name.to_owned();
        }
        KeyCode::Char('b') if ctrl => app.editor.toggle_bold(),
        KeyCode::Tab => app.editor.cycle_selection(),
        KeyCode::Enter => begin_text_selected(app),
        KeyCode::Delete | KeyCode::Backspace => {
            if !app.editor.delete_selected() {
                app.editor.delete_slide();
            }
            app.images.clear();
        }
        KeyCode::Char('[') => app.editor.send_backward(),
        KeyCode::Char(']') => app.editor.bring_forward(),
        KeyCode::Left => nudge(app, if ctrl { Handle::W } else { Handle::Move }, -step, 0.0),
        KeyCode::Right => nudge(app, if ctrl { Handle::E } else { Handle::Move }, step, 0.0),
        KeyCode::Up if ctrl && shift => app
            .editor
            .reorder_slide(app.editor.slide_index.saturating_sub(1)),
        KeyCode::Down if ctrl && shift => {
            let next = app.editor.slide_index + 1;
            app.editor.reorder_slide(next);
        }
        KeyCode::Up => nudge(app, if ctrl { Handle::N } else { Handle::Move }, 0.0, -step),
        KeyCode::Down => nudge(app, if ctrl { Handle::S } else { Handle::Move }, 0.0, step),
        KeyCode::Char('+') | KeyCode::Char('=') => app.editor.adjust_font(4.0),
        KeyCode::Char('-') => app.editor.adjust_font(-4.0),
        _ => {}
    }
}

fn nudge(app: &mut App, handle: Handle, dx: f32, dy: f32) {
    if app.editor.selected.is_none() {
        match handle {
            Handle::Move if dy < 0.0 || dx < 0.0 => {
                app.editor
                    .select_slide(app.editor.slide_index.saturating_sub(1));
            }
            Handle::Move => {
                let next =
                    (app.editor.slide_index + 1).min(app.editor.slide_count().saturating_sub(1));
                app.editor.select_slide(next);
            }
            _ => {}
        }
        return;
    }
    app.editor.nudge(handle, dx, dy);
}

fn on_mouse(app: &mut App, mouse: MouseEvent) {
    if matches!(app.mode, Mode::Help) {
        if matches!(mouse.kind, MouseEventKind::Down(_)) {
            app.mode = Mode::Normal;
        }
        return;
    }
    if let Mode::Present { index } = app.mode {
        if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
            let len = app.editor.slide_count();
            let mut show = crate::slideshow::Slideshow::start(index, len).unwrap();
            if mouse.column >= app.zones.canvas.x + app.zones.canvas.width / 2 {
                show.advance();
            } else {
                show.back();
            }
            app.mode = Mode::Present {
                index: show.index(),
            };
        }
        return;
    }
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => mouse_down(app, mouse.column, mouse.row),
        MouseEventKind::Drag(MouseButton::Left) => mouse_drag(app, mouse.column, mouse.row),
        MouseEventKind::Up(MouseButton::Left) => mouse_up(app, mouse.column, mouse.row),
        MouseEventKind::ScrollUp => scroll(app, mouse.column, mouse.row, true),
        MouseEventKind::ScrollDown => scroll(app, mouse.column, mouse.row, false),
        _ => {}
    }
}

fn mouse_down(app: &mut App, col: u16, row: u16) {
    if let Some((_, tool)) = app
        .zones
        .tools
        .iter()
        .find(|(rect, _)| contains(*rect, col, row))
    {
        run_tool(app, *tool);
        return;
    }
    if let Some((_, action)) = app
        .zones
        .props
        .iter()
        .find(|(rect, _)| contains(*rect, col, row))
        .copied()
    {
        run_prop(app, action);
        return;
    }
    if contains(app.zones.thumbs, col, row) {
        if let Some(index) = thumb_index(app, row) {
            app.thumb_press = Some(index);
            app.editor.select_slide(index);
        }
        return;
    }
    if !contains(app.zones.canvas, col, row) {
        return;
    }
    let (nx, ny) = view::from_cells(app.zones.canvas, col, row);
    let hit = app.editor.current().hit_test(nx, ny);
    app.editor.select_element(hit);
    let Some(id) = hit else {
        app.mode = Mode::Normal;
        return;
    };
    let rect = app
        .editor
        .current()
        .element(id)
        .map(|element| view::to_cells(app.zones.canvas, element.frame));
    let handle = rect
        .and_then(|rect| view::handle_at(rect, col, row))
        .unwrap_or(Handle::Move);
    let origin = app
        .editor
        .current()
        .element(id)
        .map(|element| element.frame)
        .unwrap_or_default();
    let crop = if app.crop_mode {
        app.editor.image_crop(id)
    } else {
        None
    };
    app.drag = Some(crate::term::app::Drag {
        id,
        handle,
        origin,
        crop,
        start_nx: nx,
        start_ny: ny,
        changed: false,
    });
    if let Some((last_id, when)) = app.last_click {
        if last_id == id && when.elapsed() < Duration::from_millis(400) {
            begin_text(app, id);
            app.drag = None;
        }
    }
    app.last_click = Some((id, Instant::now()));
}

fn mouse_drag(app: &mut App, col: u16, row: u16) {
    let Some(drag) = app.drag else {
        return;
    };
    let (nx, ny) = view::from_cells(app.zones.canvas, col, row);
    let dx = nx - drag.start_nx;
    let dy = ny - drag.start_ny;
    if dx.abs() + dy.abs() < 0.002 {
        return;
    }
    if !drag.changed {
        app.editor.begin_gesture();
    }
    if let Some(crop) = drag.crop {
        let mut crop = crop;
        crop.left = (crop.left - dx).max(0.0);
        crop.right = (crop.right + dx).max(0.0);
        crop.top = (crop.top - dy).max(0.0);
        crop.bottom = (crop.bottom + dy).max(0.0);
        let id = drag.id;
        app.editor.set_crop(id, crop);
        app.images.clear();
    } else {
        let frame = apply_handle(drag.origin, drag.handle, dx, dy);
        app.editor.set_frame(drag.id, frame);
    }
    if let Some(drag) = app.drag.as_mut() {
        drag.changed = true;
    }
}

fn mouse_up(app: &mut App, _col: u16, row: u16) {
    if let Some(from) = app.thumb_press.take() {
        if let Some(to) = thumb_index(app, row) {
            if from != to {
                app.editor.select_slide(from);
                app.editor.reorder_slide(to);
            }
        }
    }
    app.drag = None;
}

fn scroll(app: &mut App, col: u16, row: u16, up: bool) {
    if contains(app.zones.thumbs, col, row) {
        let index = if up {
            app.editor.slide_index.saturating_sub(1)
        } else {
            (app.editor.slide_index + 1).min(app.editor.slide_count().saturating_sub(1))
        };
        app.editor.select_slide(index);
        return;
    }
    if up {
        app.editor.adjust_font(2.0);
    } else {
        app.editor.adjust_font(-2.0);
    }
}

fn thumb_index(app: &App, row: u16) -> Option<usize> {
    if !contains(app.zones.thumbs, app.zones.thumbs.x, row) {
        return None;
    }
    let stride = app.zones.thumb_stride.max(1);
    let slot = (row.saturating_sub(app.zones.thumbs.y) / stride) as usize;
    let index = app.zones.thumb_start + slot;
    (index < app.editor.slide_count()).then_some(index)
}

fn run_tool(app: &mut App, tool: Tool) {
    match tool {
        Tool::Text => {
            let id = app.editor.add_text();
            begin_text(app, id);
        }
        Tool::Shape => {
            let kind = app.shape_kind;
            app.editor.add_shape(kind);
            app.shape_kind = kind.next();
        }
        Tool::Image => prompt(app, PromptKind::Image),
        Tool::Layout => app.editor.cycle_layout(),
        Tool::Theme => {
            app.editor.cycle_theme();
            app.status = app.editor.theme().name.to_owned();
        }
        Tool::Undo => {
            app.editor.undo();
            app.images.clear();
        }
        Tool::Redo => {
            app.editor.redo();
            app.images.clear();
        }
        Tool::Present => start_present(app),
        Tool::Save => save(app),
        Tool::Open => prompt(app, PromptKind::Open),
        Tool::Export => prompt(app, PromptKind::Export),
    }
}

fn run_prop(app: &mut App, action: PropAction) {
    match action {
        PropAction::FontDown => app.editor.adjust_font(-4.0),
        PropAction::FontUp => app.editor.adjust_font(4.0),
        PropAction::Bold => app.editor.toggle_bold(),
        PropAction::Italic => app.editor.toggle_italic(),
        PropAction::Align => app.editor.cycle_align(),
        PropAction::TextColor => app.editor.cycle_text_color(),
        PropAction::Fill => app.editor.cycle_fill(),
        PropAction::Shape => app.editor.cycle_shape_kind(),
        PropAction::CropIn => {
            app.editor.nudge_crop(0.05);
            app.images.clear();
        }
        PropAction::CropOut => {
            app.editor.nudge_crop(-0.05);
            app.images.clear();
        }
        PropAction::CropReset => {
            app.editor.reset_crop();
            app.images.clear();
        }
        PropAction::Layout => app.editor.cycle_layout(),
        PropAction::Background => app.editor.cycle_background(),
        PropAction::Theme => app.editor.cycle_theme(),
        PropAction::Forward => app.editor.bring_forward(),
        PropAction::Back => app.editor.send_backward(),
    }
}

fn start_present(app: &mut App) {
    app.mode = Mode::Present {
        index: app.editor.slide_index,
    };
}

fn begin_text_selected(app: &mut App) {
    let Some(id) = app.editor.selected else {
        return;
    };
    begin_text(app, id);
}

fn begin_text(app: &mut App, id: u64) {
    let is_text = app
        .editor
        .current()
        .element(id)
        .and_then(|element| element.text_content())
        .is_some();
    if !is_text {
        return;
    }
    app.crop_mode = false;
    app.editor.begin_gesture();
    let cursor = text_of(&app.editor, id).map(str::len).unwrap_or(0);
    app.editor.select_element(Some(id));
    app.mode = Mode::Text { id, cursor };
}

fn save(app: &mut App) {
    if let Some(path) = app.editor.path.clone() {
        match session::save(&mut app.editor, &path) {
            Ok(()) => app.status = "Saved".into(),
            Err(error) => app.status = error.to_string(),
        }
    } else {
        prompt(app, PromptKind::Save);
    }
}

fn prompt(app: &mut App, kind: PromptKind) {
    app.mode = Mode::Prompt {
        kind,
        buffer: String::new(),
    };
}

pub fn maybe_autosave(app: &mut App) {
    if !app.editor.dirty {
        return;
    }
    let due = app
        .autosaved
        .is_none_or(|instant| instant.elapsed() >= Duration::from_secs(2));
    if !due {
        return;
    }
    match session::autosave(&app.editor) {
        Ok(_) => {
            app.autosaved = Some(Instant::now());
            if app.status == "Ready" {
                app.status = "Autosaved".into();
            }
        }
        Err(error) => app.status = error.to_string(),
    }
}

pub fn save_on_quit(app: &mut App) {
    if app.editor.dirty {
        let _ = session::autosave(&app.editor);
    }
}
