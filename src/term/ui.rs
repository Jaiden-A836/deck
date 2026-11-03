//! Industrial Forge layout: toolbar, thumbnails, canvas, properties.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::StatefulImage;

use crate::color::{self, Rgb};
use crate::model::element::{Element, ElementBody};
use crate::term::app::{App, ImageKey, Mode, PropAction, Tool, Zones};
use crate::term::view::{self, cell_color};

const CHROME: Rgb = color::SLATE;
const TEXT: Rgb = color::WARM;
const MUTED: Rgb = color::STEEL;
const ACCENT: Rgb = color::BURNT;

pub fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    if matches!(app.mode, Mode::Present { .. }) {
        let rows = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(area);
        let zones = Zones {
            canvas: rows[0],
            ..Zones::default()
        };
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
        Constraint::Length(20),
        Constraint::Min(16),
        Constraint::Length(28),
    ])
    .split(rows[1]);

    let mut zones = Zones::default();
    draw_toolbar(frame, rows[0], app, &mut zones);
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

fn draw_toolbar(frame: &mut Frame<'_>, area: Rect, app: &App, zones: &mut Zones) {
    view::fill(frame, area, cell_color(color::GRAPHITE));
    let items = [
        ("Text", Tool::Text),
        ("Shape", Tool::Shape),
        ("Image", Tool::Image),
        ("Layout", Tool::Layout),
        ("Theme", Tool::Theme),
        ("Undo", Tool::Undo),
        ("Redo", Tool::Redo),
        ("Present", Tool::Present),
        ("Save", Tool::Save),
        ("Open", Tool::Open),
        ("Export", Tool::Export),
    ];
    let mut x = area.x;
    for (label, tool) in items {
        let text = format!(" {label} ");
        let width = text.chars().count() as u16;
        if x.saturating_add(width) > area.right() {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let active = matches!(tool, Tool::Present) && matches!(app.mode, Mode::Present { .. });
        let style = if active {
            Style::default()
                .fg(cell_color(color::GRAPHITE))
                .bg(cell_color(ACCENT))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(cell_color(TEXT)).bg(cell_color(CHROME))
        };
        view::label(frame, x, area.y, &text, style);
        zones.tools.push((rect, tool));
        x = x.saturating_add(width);
    }
}

fn draw_thumbs(frame: &mut Frame<'_>, area: Rect, app: &App, zones: &mut Zones) {
    let block = panel("Slides");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    zones.thumbs = inner;
    zones.thumb_stride = 3;
    let visible = (inner.height / 3).max(1) as usize;
    let start = app.editor.slide_index.saturating_sub(visible / 2);
    zones.thumb_start = start;
    for slot in 0..visible {
        let index = start + slot;
        if index >= app.editor.slide_count() {
            break;
        }
        let y = inner.y.saturating_add((slot as u16).saturating_mul(3));
        if y >= inner.bottom() {
            break;
        }
        let selected = index == app.editor.slide_index;
        let style = if selected {
            Style::default()
                .fg(cell_color(color::GRAPHITE))
                .bg(cell_color(ACCENT))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(cell_color(TEXT))
                .bg(cell_color(color::GRAPHITE))
        };
        let label = app.editor.label(index);
        view::label(frame, inner.x, y, &format!(" {:>2} ", index + 1), style);
        if y + 1 < inner.bottom() {
            view::label(
                frame,
                inner.x,
                y + 1,
                &format!(
                    " {label:<width$}",
                    width = inner.width.saturating_sub(1) as usize
                ),
                Style::default().fg(cell_color(if selected { TEXT } else { MUTED })),
            );
        }
    }
}

fn draw_canvas_chrome(frame: &mut Frame<'_>, area: Rect, app: &App) -> Rect {
    let title = format!(
        " {} {}/{} ",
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
    let elements: Vec<Element> = app.editor.project.slides[slide_index].elements.clone();
    let selected = app.editor.selected;
    for element in &elements {
        let rect = view::to_cells(canvas, element.frame);
        match &element.body {
            ElementBody::Shape { kind, fill, .. } => {
                view::paint_shape(frame, rect, *kind, cell_color(*fill))
            }
            ElementBody::Text { .. } => {
                let cursor = match &app.mode {
                    Mode::Text { id, cursor } if *id == element.id => Some(*cursor),
                    _ => None,
                };
                view::paint_text(frame, rect, &element.body, cursor);
            }
            ElementBody::Image { asset_id, crop } => {
                if !draw_image(frame, app, rect, *asset_id, *crop) {
                    view::fill(frame, rect, cell_color(CHROME));
                    view::label(
                        frame,
                        rect.x,
                        rect.y,
                        " IMG",
                        Style::default().fg(cell_color(TEXT)),
                    );
                }
            }
            ElementBody::Media { kind, label, .. } => {
                view::paint_media(frame, rect, *kind, label);
            }
        }
        if selected == Some(element.id) && !matches!(app.mode, Mode::Present { .. }) {
            view::paint_selection(frame, rect);
        }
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
        if app.images.len() > 24 {
            app.images.clear();
        }
        app.images
            .insert(key, app.picker.new_resize_protocol(image));
    }
    let Some(protocol) = app.images.get_mut(&key) else {
        return false;
    };
    frame.render_stateful_widget(StatefulImage::new(), rect, protocol);
    true
}

fn draw_props(frame: &mut Frame<'_>, area: Rect, app: &App, zones: &mut Zones) {
    let block = panel("Properties");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let mut rows = Vec::new();
    let theme = app.editor.theme().name;
    let layout = app.editor.current().layout.label();
    rows.push((format!("Theme  {theme}"), PropAction::Theme));
    rows.push((format!("Layout {layout}"), PropAction::Layout));
    rows.push(("Background".to_owned(), PropAction::Background));
    if let Some(id) = app.editor.selected {
        if let Some(element) = app.editor.current().element(id) {
            let frame_label = format!(
                "x{:.0} y{:.0} w{:.0} h{:.0}",
                element.frame.x * 100.0,
                element.frame.y * 100.0,
                element.frame.w * 100.0,
                element.frame.h * 100.0
            );
            rows.push((frame_label, PropAction::Forward));
            rows.push(("Send back".to_owned(), PropAction::Back));
            match &element.body {
                ElementBody::Text { content, style } => {
                    let preview: String = content.chars().take(16).collect();
                    rows.push((format!("Text  {preview}"), PropAction::Align));
                    rows.push((format!("Size  {:.0}", style.size), PropAction::FontUp));
                    rows.push(("Size -".to_owned(), PropAction::FontDown));
                    rows.push((format!("Bold  {}", on(style.bold)), PropAction::Bold));
                    rows.push((format!("Italic {}", on(style.italic)), PropAction::Italic));
                    rows.push((
                        format!("Align {}", align_name(style.align)),
                        PropAction::Align,
                    ));
                    rows.push((
                        format!("Color {}", style.color.to_hex()),
                        PropAction::TextColor,
                    ));
                }
                ElementBody::Shape { kind, fill, .. } => {
                    rows.push((format!("Shape {}", kind.label()), PropAction::Shape));
                    rows.push((format!("Fill  {}", fill.to_hex()), PropAction::Fill));
                }
                ElementBody::Image { crop, .. } => {
                    rows.push((
                        format!("Crop {:.0}%", (crop.left + crop.top) * 50.0),
                        PropAction::CropIn,
                    ));
                    rows.push(("Crop out".to_owned(), PropAction::CropOut));
                    rows.push(("Crop reset".to_owned(), PropAction::CropReset));
                }
                ElementBody::Media { kind, source, .. } => {
                    rows.push((format!("{}  {source}", kind.label()), PropAction::Forward));
                }
            }
        }
    }
    for (offset, (label, action)) in rows.into_iter().enumerate() {
        let y = inner.y.saturating_add(offset as u16);
        if y >= inner.bottom() {
            break;
        }
        let rect = Rect::new(inner.x, y, inner.width, 1);
        view::label(
            frame,
            inner.x,
            y,
            &format!(
                " {label:<width$}",
                width = inner.width.saturating_sub(1) as usize
            ),
            Style::default()
                .fg(cell_color(TEXT))
                .bg(cell_color(color::GRAPHITE)),
        );
        zones.props.push((rect, action));
    }
}

fn draw_status(frame: &mut Frame<'_>, area: Rect, app: &App) {
    view::fill(frame, area, cell_color(color::GRAPHITE));
    let dirty = if app.editor.dirty { "*" } else { "" };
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
        Mode::Prompt { kind, buffer } => {
            let name = match kind {
                crate::term::app::PromptKind::Open => "open",
                crate::term::app::PromptKind::Save => "save",
                crate::term::app::PromptKind::Image => "image",
                crate::term::app::PromptKind::Media => "media",
                crate::term::app::PromptKind::Export => "export",
            };
            let text = format!("{name}: {buffer}");
            view::label(
                frame,
                area.x,
                area.y,
                &truncate(&text, area.width as usize),
                prompt_style(),
            );
            return;
        }
        Mode::Present { index } => {
            let text = format!(
                "present {}/{}   arrows  click  esc",
                index + 1,
                app.editor.slide_count()
            );
            view::label(
                frame,
                area.x,
                area.y,
                &truncate(&text, area.width as usize),
                prompt_style(),
            );
            return;
        }
        Mode::Help => "help",
    };
    let text = format!(
        " {dirty}{path}  {mode}  {}  {}  ? help",
        app.caps.summary(),
        app.status
    );
    view::label(
        frame,
        area.x,
        area.y,
        &truncate(&text, area.width as usize),
        Style::default().fg(cell_color(MUTED)),
    );
}

fn draw_help(frame: &mut Frame<'_>, area: Rect) {
    let help = Paragraph::new(vec![
        Line::from("Deck"),
        Line::from("Mouse: select, drag, resize from edges"),
        Line::from("Arrows move   Shift+arrows resize"),
        Line::from("Enter edit text   Esc back   q quit"),
        Line::from("Ctrl+S save  Ctrl+O open  Ctrl+Z undo"),
        Line::from("Ctrl+Y redo  Ctrl+N slide  Ctrl+D duplicate"),
        Line::from("F5 present   Delete removes selection"),
        Line::from("t text  s shape  i image  u media  c crop"),
        Line::from("Open .deck, .pptx, .ics, or .md"),
        Line::from("Click a properties row to change it"),
    ])
    .block(panel("Help"))
    .wrap(Wrap { trim: false })
    .style(
        Style::default()
            .fg(cell_color(TEXT))
            .bg(cell_color(color::GRAPHITE)),
    );
    let width = area.width.min(54);
    let height = area.height.min(14);
    let rect = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(help, rect);
}

fn panel(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .title(format!(" {title} "))
        .border_style(Style::default().fg(cell_color(MUTED)))
        .style(
            Style::default()
                .bg(cell_color(color::GRAPHITE))
                .fg(cell_color(TEXT)),
        )
}

fn prompt_style() -> Style {
    Style::default()
        .fg(cell_color(color::GRAPHITE))
        .bg(cell_color(ACCENT))
}

fn on(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn align_name(align: crate::model::element::Align) -> &'static str {
    match align {
        crate::model::element::Align::Left => "left",
        crate::model::element::Align::Center => "center",
        crate::model::element::Align::Right => "right",
    }
}

fn truncate(text: &str, width: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index + 1 >= width && text.chars().count() > width {
            break;
        }
        out.push(ch);
    }
    out
}
