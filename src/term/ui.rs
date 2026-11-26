//! Industrial Forge layout: toolbar, thumbnails, canvas, properties.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::StatefulImage;

use crate::color::{self, Rgb};
use crate::model::element::ElementBody;
use crate::term::app::{App, ImageKey, Mode, PropAction, Tool, Zones};
use crate::term::view::{self, cell_color};

const CACHE_LIMIT: usize = 32;

struct ToolItem {
    label: &'static str,
    tool: Tool,
    group: u8,
    primary: bool,
}

const TOOLS: &[ToolItem] = &[
    ToolItem {
        label: " Text ",
        tool: Tool::Text,
        group: 0,
        primary: false,
    },
    ToolItem {
        label: " Shape ",
        tool: Tool::Shape,
        group: 0,
        primary: false,
    },
    ToolItem {
        label: " Image ",
        tool: Tool::Image,
        group: 0,
        primary: false,
    },
    ToolItem {
        label: " Layout ",
        tool: Tool::Layout,
        group: 0,
        primary: false,
    },
    ToolItem {
        label: " Theme ",
        tool: Tool::Theme,
        group: 0,
        primary: false,
    },
    ToolItem {
        label: " Undo ",
        tool: Tool::Undo,
        group: 1,
        primary: false,
    },
    ToolItem {
        label: " Redo ",
        tool: Tool::Redo,
        group: 1,
        primary: false,
    },
    ToolItem {
        label: " Present ",
        tool: Tool::Present,
        group: 2,
        primary: true,
    },
    ToolItem {
        label: " Save ",
        tool: Tool::Save,
        group: 3,
        primary: false,
    },
    ToolItem {
        label: " Open ",
        tool: Tool::Open,
        group: 3,
        primary: false,
    },
    ToolItem {
        label: " Export ",
        tool: Tool::Export,
        group: 3,
        primary: false,
    },
];

pub fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let mut zones = std::mem::take(&mut app.zones);
    zones.tools.clear();
    zones.props.clear();
    let area = frame.area();
    if matches!(app.mode, Mode::Present { .. }) {
        let rows = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(area);
        zones.canvas = rows[0];
        draw_slide(frame, rows[0], app);
        draw_status(frame, rows[1], app);
        app.zones = zones;
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .split(area);
    let body = Layout::horizontal([
        Constraint::Length(18),
        Constraint::Min(16),
        Constraint::Length(26),
    ])
    .split(rows[1]);

    draw_toolbar(frame, rows[0], &mut zones);
    draw_thumbs(frame, body[0], app, &mut zones);
    let canvas = draw_canvas_chrome(frame, body[1], app);
    zones.canvas = canvas;
    draw_slide(frame, canvas, app);
    draw_props(frame, body[2], app, &mut zones);
    draw_status(frame, rows[2], app);
    if matches!(app.mode, Mode::Help) {
        draw_help(frame, canvas);
    }
    app.zones = zones;
}

fn draw_toolbar(frame: &mut Frame<'_>, area: Rect, zones: &mut Zones) {
    let bg = bg_style(color::GRAPHITE);
    frame.buffer_mut().set_style(area, bg);
    let mut x = area.x;
    let mut group = 0u8;
    x = put(frame, x, area.y, area.right(), " }{ ", accent_style());
    for item in TOOLS {
        if item.group != group {
            group = item.group;
            x = x.saturating_add(1);
        }
        let label = format!(" {} ", item.label);
        let width = label.chars().count() as u16;
        if x.saturating_add(width) > area.right() {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let style = if item.primary {
            forge_ui::kit::button_on_style()
        } else {
            forge_ui::kit::button_style()
        };
        put(frame, x, area.y, area.right(), &label, style);
        zones.tools.push((rect, item.tool));
        x = x.saturating_add(width + 1);
    }
}

fn draw_thumbs(frame: &mut Frame<'_>, area: Rect, app: &App, zones: &mut Zones) {
    let block = panel("Slides");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    zones.thumbs = inner;
    zones.thumb_stride = 2;
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let visible = (inner.height / 2).max(1) as usize;
    let start = app.editor.slide_index.saturating_sub(visible / 2);
    zones.thumb_start = start;
    let buf = frame.buffer_mut();
    for slot in 0..visible {
        let index = start + slot;
        if index >= app.editor.slide_count() {
            break;
        }
        let y = inner.y.saturating_add((slot as u16).saturating_mul(2));
        if y >= inner.bottom() {
            break;
        }
        let selected = index == app.editor.slide_index;
        let row_bg = if selected { color::SLATE } else { color::DEEP };
        let row = Rect::new(inner.x, y, inner.width, 1);
        buf.set_style(row, bg_style(row_bg));
        let num_style = if selected {
            accent_style()
                .bg(cell_color(row_bg))
                .add_modifier(if view::plain() {
                    Modifier::REVERSED | Modifier::BOLD
                } else {
                    Modifier::BOLD
                })
        } else {
            steel_style().bg(cell_color(row_bg))
        };
        let num = format!("{:>2}", index + 1);
        buf.set_stringn(
            inner.x,
            y,
            format!(" {num}"),
            inner.width as usize,
            num_style,
        );
        if y + 1 < inner.bottom() {
            let name_row = Rect::new(inner.x, y + 1, inner.width, 1);
            buf.set_style(name_row, bg_style(row_bg));
            let name_style = if selected {
                text_style()
                    .bg(cell_color(row_bg))
                    .add_modifier(if view::plain() {
                        Modifier::REVERSED
                    } else {
                        Modifier::empty()
                    })
            } else {
                muted_style().bg(cell_color(row_bg))
            };
            let label = app.editor.label(index);
            buf.set_stringn(
                inner.x,
                y + 1,
                format!(" {label}"),
                inner.width as usize,
                name_style,
            );
        }
    }
}

fn draw_canvas_chrome(frame: &mut Frame<'_>, area: Rect, app: &App) -> Rect {
    let title = format!(
        "{}  {}/{}",
        app.editor.label(app.editor.slide_index),
        app.editor.slide_index + 1,
        app.editor.slide_count()
    );
    let block = panel(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

fn draw_slide(frame: &mut Frame<'_>, canvas: Rect, app: &mut App) {
    let slide_index = match app.mode {
        Mode::Present { index } => index,
        _ => app.editor.slide_index,
    };
    let background = {
        let project = &app.editor.project;
        let slide = &project.slides[slide_index];
        view::slide_color(project, slide)
    };
    view::fill(frame, canvas, cell_color(background));
    let selected = app.editor.selected;
    let editing = match app.mode {
        Mode::Text { id, cursor } => Some((id, cursor)),
        _ => None,
    };
    let presenting = matches!(app.mode, Mode::Present { .. });
    let mut images = Vec::new();
    let mut selected_rect = None;
    {
        let elements = &app.editor.project.slides[slide_index].elements;
        for element in elements {
            let rect = view::to_cells(canvas, element.frame);
            match &element.body {
                ElementBody::Shape { kind, fill, .. } => {
                    view::paint_shape(frame, rect, *kind, cell_color(*fill))
                }
                ElementBody::Text { .. } => {
                    let cursor =
                        editing.and_then(|(id, cursor)| (id == element.id).then_some(cursor));
                    view::paint_text(frame, rect, &element.body, cursor);
                }
                ElementBody::Image { asset_id, crop } => {
                    images.push((rect, *asset_id, *crop));
                }
                ElementBody::Media { kind, label, .. } => {
                    view::paint_media(frame, rect, *kind, label);
                }
            }
            if selected == Some(element.id) && !presenting {
                selected_rect = Some(rect);
            }
        }
    }
    for (rect, asset_id, crop) in images {
        if !draw_image(frame, app, rect, asset_id, crop) {
            view::fill(frame, rect, cell_color(color::SLATE));
            view::label(frame, rect.x, rect.y, " IMG", text_style());
        }
    }
    if let Some(rect) = selected_rect {
        view::paint_selection(frame, rect);
    }
}

fn draw_image(
    frame: &mut Frame<'_>,
    app: &mut App,
    rect: Rect,
    asset_id: u64,
    crop: crate::model::element::Crop,
) -> bool {
    if rect.width == 0 || rect.height == 0 {
        return false;
    }
    let key = ImageKey {
        asset: asset_id,
        crop: (
            (crop.left * 1000.0) as u16,
            (crop.top * 1000.0) as u16,
            (crop.right * 1000.0) as u16,
            (crop.bottom * 1000.0) as u16,
        ),
        w: rect.width,
        h: rect.height,
    };
    if !app.images.contains_key(&key) {
        let Some(asset) = app.editor.assets.get(asset_id) else {
            return false;
        };
        let Ok(image) = crate::io::raster::decode_asset(asset, crop) else {
            return false;
        };
        while app.images.len() >= CACHE_LIMIT {
            let Some(old) = app.image_order.first().copied() else {
                app.clear_images();
                break;
            };
            app.image_order.remove(0);
            app.images.remove(&old);
        }
        app.image_order.push(key);
        app.images
            .insert(key, app.picker.new_resize_protocol(image));
    }
    let Some(protocol) = app.images.get_mut(&key) else {
        return false;
    };
    frame.render_stateful_widget(StatefulImage::new(), rect, protocol);
    true
}

struct PropRow {
    label: String,
    action: PropAction,
    swatch: Option<Rgb>,
    on: Option<bool>,
}

fn draw_props(frame: &mut Frame<'_>, area: Rect, app: &App, zones: &mut Zones) {
    let block = panel("Properties");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let mut rows = Vec::new();
    rows.push(PropRow {
        label: format!("Theme  {}", app.editor.theme().name),
        action: PropAction::Theme,
        swatch: None,
        on: None,
    });
    rows.push(PropRow {
        label: format!("Layout {}", app.editor.current().layout.label()),
        action: PropAction::Layout,
        swatch: None,
        on: None,
    });
    rows.push(PropRow {
        label: "Background".to_owned(),
        action: PropAction::Background,
        swatch: Some(view::slide_color(&app.editor.project, app.editor.current())),
        on: None,
    });
    if let Some(id) = app.editor.selected {
        if let Some(element) = app.editor.current().element(id) {
            rows.push(PropRow {
                label: format!(
                    "Frame  {:.0},{:.0} {:.0}x{:.0}",
                    element.frame.x * 100.0,
                    element.frame.y * 100.0,
                    element.frame.w * 100.0,
                    element.frame.h * 100.0
                ),
                action: PropAction::Forward,
                swatch: None,
                on: None,
            });
            rows.push(PropRow {
                label: "Send back".to_owned(),
                action: PropAction::Back,
                swatch: None,
                on: None,
            });
            match &element.body {
                ElementBody::Text { content, style } => {
                    let preview: String = content.chars().take(18).collect();
                    rows.push(PropRow {
                        label: format!("Text   {preview}"),
                        action: PropAction::Align,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: format!("Size   {:.0}", style.size),
                        action: PropAction::FontUp,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: "Smaller".to_owned(),
                        action: PropAction::FontDown,
                        swatch: None,
                        on: None,
                    });
                    rows.push(flag_row("Bold", style.bold, PropAction::Bold));
                    rows.push(flag_row("Italic", style.italic, PropAction::Italic));
                    rows.push(PropRow {
                        label: format!("Align  {}", align_name(style.align)),
                        action: PropAction::Align,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: format!("Color  {}", style.color.to_hex()),
                        action: PropAction::TextColor,
                        swatch: Some(style.color),
                        on: None,
                    });
                }
                ElementBody::Shape { kind, fill, .. } => {
                    rows.push(PropRow {
                        label: format!("Shape  {}", kind.label()),
                        action: PropAction::Shape,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: format!("Fill   {}", fill.to_hex()),
                        action: PropAction::Fill,
                        swatch: Some(*fill),
                        on: None,
                    });
                }
                ElementBody::Image { crop, .. } => {
                    rows.push(PropRow {
                        label: format!("Crop   {:.0}%", (crop.left + crop.top) * 50.0),
                        action: PropAction::CropIn,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: "Crop out".to_owned(),
                        action: PropAction::CropOut,
                        swatch: None,
                        on: None,
                    });
                    rows.push(PropRow {
                        label: "Crop reset".to_owned(),
                        action: PropAction::CropReset,
                        swatch: None,
                        on: None,
                    });
                }
                ElementBody::Media { kind, source, .. } => {
                    rows.push(PropRow {
                        label: format!("{}  {source}", kind.label()),
                        action: PropAction::Forward,
                        swatch: None,
                        on: None,
                    });
                }
            }
        }
    }
    for (offset, row) in rows.iter().enumerate() {
        let y = inner.y.saturating_add(offset as u16);
        if y >= inner.bottom() {
            break;
        }
        let rect = Rect::new(inner.x, y, inner.width, 1);
        paint_prop(frame, rect, row);
        zones.props.push((rect, row.action));
    }
}

fn flag_row(name: &str, on: bool, action: PropAction) -> PropRow {
    PropRow {
        label: format!("{name:<6} {}", if on { "on" } else { "off" }),
        action,
        swatch: None,
        on: Some(on),
    }
}

fn paint_prop(frame: &mut Frame<'_>, rect: Rect, row: &PropRow) {
    let bg = cell_color(color::DEEP);
    frame.buffer_mut().set_style(rect, bg_style(color::DEEP));
    let mut x = rect.x;
    if let Some(color) = row.swatch {
        frame.buffer_mut().set_stringn(
            x,
            rect.y,
            " █",
            2.min(rect.width as usize),
            Style::default().fg(cell_color(color)).bg(bg),
        );
        x = x.saturating_add(2.min(rect.width));
    }
    let style = if row.on == Some(true) {
        ok_style().bg(bg)
    } else if row.on == Some(false) {
        muted_style().bg(bg)
    } else {
        text_style().bg(bg)
    };
    let room = rect.right().saturating_sub(x) as usize;
    frame
        .buffer_mut()
        .set_stringn(x, rect.y, format!(" {}", row.label), room, style);
}

fn draw_status(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let y = area.y;
    let right = area.right();
    match &app.mode {
        Mode::Prompt { kind, buffer } => {
            view::fill(frame, area, cell_color(color::DEEP));
            let name = match kind {
                crate::term::app::PromptKind::Open => "open",
                crate::term::app::PromptKind::Save => "save",
                crate::term::app::PromptKind::Image => "image",
                crate::term::app::PromptKind::Media => "media",
                crate::term::app::PromptKind::Export => "export",
            };
            let mut x = put(
                frame,
                area.x,
                y,
                right,
                " ",
                accent_style().bg(cell_color(color::DEEP)),
            );
            x = put(
                frame,
                x,
                y,
                right,
                name,
                accent_style()
                    .bg(cell_color(color::DEEP))
                    .add_modifier(Modifier::BOLD),
            );
            x = put(
                frame,
                x,
                y,
                right,
                " › ",
                accent_style().bg(cell_color(color::DEEP)),
            );
            put(
                frame,
                x,
                y,
                right,
                buffer,
                text_style().bg(cell_color(color::DEEP)),
            );
            return;
        }
        Mode::Present { index } => {
            view::fill(frame, area, cell_color(color::GRAPHITE));
            let x = put(
                frame,
                area.x,
                y,
                right,
                " present",
                accent_style().add_modifier(Modifier::BOLD),
            );
            let rest = format!(
                "  {}/{}   arrows  click  esc",
                index + 1,
                app.editor.slide_count()
            );
            put(frame, x, y, right, &rest, steel_style());
            return;
        }
        _ => {}
    }
    view::fill(frame, area, cell_color(color::GRAPHITE));
    let path = app
        .editor
        .path
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("untitled");
    let mode = match &app.mode {
        Mode::Normal if app.crop_mode => "crop",
        Mode::Normal => "edit",
        Mode::Text { .. } => "text",
        Mode::Help => "help",
        Mode::Prompt { .. } | Mode::Present { .. } => "edit",
    };
    let mut x = area.x;
    if app.editor.dirty {
        x = put(frame, x, y, right, "*", warn_style());
    } else {
        x = put(frame, x, y, right, " ", steel_style());
    }
    x = put(frame, x, y, right, path, text_style());
    x = put(frame, x, y, right, "  ", steel_style());
    let mode_style = if mode == "edit" {
        steel_style()
    } else {
        accent_style().add_modifier(Modifier::BOLD)
    };
    x = put(frame, x, y, right, mode, mode_style);
    x = put(frame, x, y, right, "  ", steel_style());
    x = put(frame, x, y, right, &app.caps.summary, steel_style());
    x = put(frame, x, y, right, "  ", steel_style());
    put(frame, x, y, right, &app.status, message_style(&app.status));
}

fn draw_help(frame: &mut Frame<'_>, area: Rect) {
    let key = if view::plain() {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        text_style().add_modifier(Modifier::BOLD)
    };
    let note = muted_style();
    let help = Paragraph::new(vec![
        line_pair("Mouse", "select, drag, resize from the edge", key, note),
        line_pair("Arrows", "move    Shift+arrows resize", key, note),
        line_pair("Enter", "edit text    Esc back    q quit", key, note),
        line_pair("Ctrl+S", "save    Ctrl+O open    Ctrl+E export", key, note),
        line_pair("Ctrl+Z", "undo    Ctrl+Y redo", key, note),
        line_pair("Ctrl+N", "new slide    Ctrl+D duplicate", key, note),
        line_pair("F5", "present    Delete removes selection", key, note),
        line_pair("t s i u c", "text, shape, image, media, crop", key, note),
        line_pair("Open", ".deck, .pptx, .ics, or .md", key, note),
        line_pair("Click", "a properties row to change it", key, note),
    ])
    .block(panel("Help"))
    .wrap(Wrap { trim: false })
    .style(text_style().bg(cell_color(color::DEEP)));
    let width = area.width.min(52);
    let height = area.height.min(14);
    let rect = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(help, rect);
}

fn line_pair(key: &str, note: &str, key_style: Style, note_style: Style) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {key:<8}"), key_style),
        Span::styled(note.to_owned(), note_style),
    ])
}

fn panel(title: &str) -> Block<'_> {
    let mark = accent_style();
    let title_style = text_style();
    Block::default()
        .borders(Borders::ALL)
        .border_style(line_style())
        .title(Line::from(vec![
            Span::styled(" |", mark),
            Span::styled(format!(" {title} "), title_style),
        ]))
        .style(text_style().bg(cell_color(color::DEEP)))
}

fn put(frame: &mut Frame<'_>, x: u16, y: u16, right: u16, text: &str, style: Style) -> u16 {
    if x >= right || text.is_empty() {
        return x;
    }
    let room = usize::from(right - x);
    frame.buffer_mut().set_stringn(x, y, text, room, style);
    x.saturating_add(text.chars().take(room).count() as u16)
}

fn message_style(text: &str) -> Style {
    if starts_with_any(
        text,
        &[
            "Saved",
            "Autosaved",
            "Opened",
            "Exported",
            "Image added",
            "Media linked",
        ],
    ) {
        ok_style()
    } else if starts_with_any(text, &["Recovered", "Last slide", "First slide"]) {
        warn_style()
    } else if contains_ascii(text, "error")
        || contains_ascii(text, "fail")
        || contains_ascii(text, "invalid")
        || contains_ascii(text, "denied")
        || contains_ascii(text, "cannot")
        || contains_ascii(text, "could not")
    {
        err_style()
    } else {
        muted_style()
    }
}

fn starts_with_any(text: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| text.starts_with(prefix))
}

fn contains_ascii(text: &str, token: &str) -> bool {
    text.as_bytes()
        .windows(token.len())
        .any(|window| window.eq_ignore_ascii_case(token.as_bytes()))
}

fn bg_style(color: Rgb) -> Style {
    Style::default().bg(cell_color(color))
}

fn text_style() -> Style {
    if view::plain() {
        Style::default()
    } else {
        Style::default().fg(cell_color(color::WARM))
    }
}

fn muted_style() -> Style {
    if view::plain() {
        Style::default().add_modifier(Modifier::DIM)
    } else {
        Style::default().fg(cell_color(color::MUTED))
    }
}

fn steel_style() -> Style {
    if view::plain() {
        Style::default().add_modifier(Modifier::DIM)
    } else {
        Style::default().fg(cell_color(color::STEEL))
    }
}

fn accent_style() -> Style {
    if view::plain() {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(cell_color(color::BURNT))
    }
}

fn line_style() -> Style {
    if view::plain() {
        Style::default()
    } else {
        Style::default().fg(cell_color(color::LINE))
    }
}

fn ok_style() -> Style {
    if view::plain() {
        Style::default()
    } else {
        Style::default().fg(cell_color(color::OK))
    }
}

fn warn_style() -> Style {
    if view::plain() {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(cell_color(color::WARN))
    }
}

fn err_style() -> Style {
    if view::plain() {
        Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default().fg(cell_color(color::ERR))
    }
}

fn align_name(align: crate::model::element::Align) -> &'static str {
    match align {
        crate::model::element::Align::Left => "left",
        crate::model::element::Align::Center => "center",
        crate::model::element::Align::Right => "right",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::term::app::App;
    use crate::term::caps::{Caps, ColorDepth};
    use ratatui::backend::TestBackend;
    use ratatui::style::Color;
    use ratatui::Terminal;
    use ratatui_image::picker::Picker;

    #[test]
    fn chrome_uses_graphite_and_deep_surfaces() {
        let caps = Caps {
            color: ColorDepth::TrueColor,
            graphics: "halfblocks".to_owned(),
            mouse: false,
            plain: false,
            summary: "truecolor, halfblocks, no mouse".to_owned(),
        };
        let mut app = App::new(Editor::new(), Picker::halfblocks(), caps);
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(0x17, 0x1B, 0x21));
        assert_eq!(buffer[(1, 0)].symbol(), "}");
        assert_eq!(buffer[(0, 1)].fg, Color::Rgb(0x48, 0x51, 0x5D));
    }
}
