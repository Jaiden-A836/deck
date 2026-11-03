//! Map slide geometry into terminal cells and paint shapes there.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use crate::color::Rgb;
use crate::geom::{Handle, NormRect};
use crate::model::element::{Align, ElementBody, MediaKind, ShapeKind};
use crate::model::project::Project;
use crate::model::slide::{Background, Slide};

pub fn cell_color(color: Rgb) -> Color {
    Color::Rgb(color.r, color.g, color.b)
}

pub fn slide_color(project: &Project, slide: &Slide) -> Rgb {
    match slide.background {
        Background::Theme => project.theme().background,
        Background::Solid { color } => color,
    }
}

pub fn to_cells(canvas: Rect, frame: NormRect) -> Rect {
    if canvas.width == 0 || canvas.height == 0 {
        return Rect::default();
    }
    let x = canvas
        .x
        .saturating_add((frame.x * f32::from(canvas.width)).round() as u16);
    let y = canvas
        .y
        .saturating_add((frame.y * f32::from(canvas.height)).round() as u16);
    let w = (frame.w * f32::from(canvas.width)).round().max(1.0) as u16;
    let h = (frame.h * f32::from(canvas.height)).round().max(1.0) as u16;
    let width = w.min(canvas.right().saturating_sub(x));
    let height = h.min(canvas.bottom().saturating_sub(y));
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn from_cells(canvas: Rect, col: u16, row: u16) -> (f32, f32) {
    let nx = f32::from(col.saturating_sub(canvas.x)) / f32::from(canvas.width.max(1));
    let ny = f32::from(row.saturating_sub(canvas.y)) / f32::from(canvas.height.max(1));
    (nx.clamp(0.0, 0.999), ny.clamp(0.0, 0.999))
}

pub fn contains(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x && row >= rect.y && col < rect.right() && row < rect.bottom()
}

pub fn handle_at(rect: Rect, col: u16, row: u16) -> Option<Handle> {
    if !contains(rect, col, row) {
        return None;
    }
    if rect.width <= 2 || rect.height <= 2 {
        return Some(Handle::Move);
    }
    let left = col == rect.x;
    let right = col + 1 == rect.right();
    let top = row == rect.y;
    let bottom = row + 1 == rect.bottom();
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => Handle::Nw,
        (_, true, true, _) => Handle::Ne,
        (true, _, _, true) => Handle::Sw,
        (_, true, _, true) => Handle::Se,
        (true, _, _, _) => Handle::W,
        (_, true, _, _) => Handle::E,
        (_, _, true, _) => Handle::N,
        (_, _, _, true) => Handle::S,
        _ => Handle::Move,
    })
}

pub fn fill(frame: &mut Frame<'_>, rect: Rect, color: Color) {
    let buf = frame.buffer_mut();
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            buf[(x, y)].set_bg(color);
        }
    }
}

pub fn paint_shape(frame: &mut Frame<'_>, rect: Rect, kind: ShapeKind, color: Color) {
    match kind {
        ShapeKind::Rectangle => fill(frame, rect, color),
        ShapeKind::Ellipse => {
            let buf = frame.buffer_mut();
            let cx = f32::from(rect.x) + f32::from(rect.width) / 2.0;
            let cy = f32::from(rect.y) + f32::from(rect.height) / 2.0;
            let rx = (f32::from(rect.width) / 2.0).max(0.5);
            let ry = (f32::from(rect.height) / 2.0).max(0.5);
            for y in rect.y..rect.bottom() {
                for x in rect.x..rect.right() {
                    let dx = (f32::from(x) + 0.5 - cx) / rx;
                    let dy = (f32::from(y) + 0.5 - cy) / ry;
                    if dx * dx + dy * dy <= 1.0 {
                        buf[(x, y)].set_bg(color);
                    }
                }
            }
        }
        ShapeKind::Triangle => {
            let buf = frame.buffer_mut();
            let ax = f32::from(rect.x) + f32::from(rect.width) / 2.0;
            let ay = f32::from(rect.y);
            let bx = f32::from(rect.right());
            let by = f32::from(rect.bottom());
            let cx = f32::from(rect.x);
            let cy = f32::from(rect.bottom());
            for y in rect.y..rect.bottom() {
                for x in rect.x..rect.right() {
                    if in_triangle(
                        [f32::from(x) + 0.5, f32::from(y) + 0.5],
                        [ax, ay],
                        [bx, by],
                        [cx, cy],
                    ) {
                        buf[(x, y)].set_bg(color);
                    }
                }
            }
        }
    }
}

fn in_triangle(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let (px, py) = (p[0], p[1]);
    let (ax, ay) = (a[0], a[1]);
    let (bx, by) = (b[0], b[1]);
    let (cx, cy) = (c[0], c[1]);
    let c1 = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
    let c2 = (cx - bx) * (py - by) - (cy - by) * (px - bx);
    let c3 = (ax - cx) * (py - cy) - (ay - cy) * (px - cx);
    (c1 >= 0.0 && c2 >= 0.0 && c3 >= 0.0) || (c1 <= 0.0 && c2 <= 0.0 && c3 <= 0.0)
}

pub fn paint_text(frame: &mut Frame<'_>, rect: Rect, body: &ElementBody, cursor: Option<usize>) {
    let ElementBody::Text { content, style } = body else {
        return;
    };
    let marked;
    let content = if let Some(cursor) = cursor {
        marked = show_cursor(content, cursor);
        marked.as_str()
    } else {
        content.as_str()
    };
    let mut modifiers = Modifier::empty();
    if style.bold {
        modifiers |= Modifier::BOLD;
    }
    if style.italic {
        modifiers |= Modifier::ITALIC;
    }
    let alignment = match style.align {
        Align::Left => ratatui::layout::Alignment::Left,
        Align::Center => ratatui::layout::Alignment::Center,
        Align::Right => ratatui::layout::Alignment::Right,
    };
    let paragraph = Paragraph::new(content)
        .style(
            Style::default()
                .fg(cell_color(style.color))
                .add_modifier(modifiers),
        )
        .alignment(alignment)
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, rect);
}

fn show_cursor(text: &str, cursor: usize) -> String {
    let cursor = if cursor >= text.len() {
        text.len()
    } else {
        text.char_indices()
            .take_while(|(index, _)| *index <= cursor)
            .last()
            .map(|(index, _)| index)
            .unwrap_or(0)
    };
    let mut marked = String::with_capacity(text.len() + 1);
    marked.push_str(&text[..cursor]);
    marked.push('▏');
    marked.push_str(&text[cursor..]);
    marked
}

pub fn paint_selection(frame: &mut Frame<'_>, rect: Rect) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let style = Style::default().fg(cell_color(crate::color::BURNT));
    let buf = frame.buffer_mut();
    for x in rect.x..rect.right() {
        buf[(x, rect.y)].set_style(style);
        buf[(x, rect.bottom() - 1)].set_style(style);
    }
    for y in rect.y..rect.bottom() {
        buf[(rect.x, y)].set_style(style);
        buf[(rect.right() - 1, y)].set_style(style);
    }
}

pub fn paint_media(frame: &mut Frame<'_>, rect: Rect, kind: MediaKind, label_text: &str) {
    fill(frame, rect, cell_color(crate::color::SLATE));
    let text = format!("{} {label_text}", kind.label());
    label(
        frame,
        rect.x,
        rect.y,
        &text,
        Style::default().fg(cell_color(crate::color::WARM)),
    );
}

pub fn label(frame: &mut Frame<'_>, x: u16, y: u16, text: &str, style: Style) {
    frame.buffer_mut().set_string(x, y, text, style);
}

pub fn line(text: &str, style: Style) -> Line<'_> {
    Line::from(Span::styled(text, style))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_prefer_corners() {
        let rect = Rect::new(10, 5, 8, 4);
        assert_eq!(handle_at(rect, 10, 5), Some(Handle::Nw));
        assert_eq!(handle_at(rect, 17, 8), Some(Handle::Se));
        assert_eq!(handle_at(rect, 13, 6), Some(Handle::Move));
        assert_eq!(handle_at(rect, 1, 1), None);
    }
}
