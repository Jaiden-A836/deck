//! Map slide geometry into terminal cells and paint shapes there.

use std::sync::atomic::{AtomicU8, Ordering};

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
use crate::term::caps::ColorDepth;

static PAINT: AtomicU8 = AtomicU8::new(3);

pub fn configure(depth: ColorDepth, plain: bool) {
    let code = match depth {
        ColorDepth::Ansi16 => 1,
        ColorDepth::Ansi256 => 2,
        ColorDepth::TrueColor => 3,
    };
    PAINT.store(if plain { code | 0x80 } else { code }, Ordering::Relaxed);
}

pub fn plain() -> bool {
    PAINT.load(Ordering::Relaxed) & 0x80 != 0
}

pub fn cell_color(color: Rgb) -> Color {
    let code = PAINT.load(Ordering::Relaxed);
    if code & 0x80 != 0 {
        return Color::Reset;
    }
    match code & 0x7f {
        1 => ansi16(color),
        2 => Color::Indexed(ansi256(color)),
        _ => Color::Rgb(color.r, color.g, color.b),
    }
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
    frame
        .buffer_mut()
        .set_style(rect, Style::default().bg(color));
}

pub fn paint_shape(frame: &mut Frame<'_>, rect: Rect, kind: ShapeKind, color: Color) {
    match kind {
        ShapeKind::Rectangle => fill(frame, rect, color),
        ShapeKind::Ellipse => {
            let buf = frame.buffer_mut();
            for y in rect.y..rect.bottom() {
                if let Some((start, end)) = ellipse_span(rect, y) {
                    for x in start..end {
                        buf[(x, y)].set_bg(color);
                    }
                }
            }
        }
        ShapeKind::Triangle => {
            let buf = frame.buffer_mut();
            for y in rect.y..rect.bottom() {
                if let Some((start, end)) = triangle_span(rect, y) {
                    for x in start..end {
                        buf[(x, y)].set_bg(color);
                    }
                }
            }
        }
    }
}

fn ellipse_span(rect: Rect, y: u16) -> Option<(u16, u16)> {
    let cx = f32::from(rect.x) + f32::from(rect.width) / 2.0;
    let cy = f32::from(rect.y) + f32::from(rect.height) / 2.0;
    let rx = (f32::from(rect.width) / 2.0).max(0.5);
    let ry = (f32::from(rect.height) / 2.0).max(0.5);
    let dy = (f32::from(y) + 0.5 - cy) / ry;
    let dy2 = dy * dy;
    if dy2 > 1.0 {
        return None;
    }
    let reach = rx * (1.0 - dy2).sqrt();
    cells_between(cx - reach, cx + reach, rect.x, rect.right() - 1)
}

fn triangle_span(rect: Rect, y: u16) -> Option<(u16, u16)> {
    let ax = f32::from(rect.x) + f32::from(rect.width) / 2.0;
    let ay = f32::from(rect.y);
    let bx = f32::from(rect.right());
    let by = f32::from(rect.bottom());
    let cx = f32::from(rect.x);
    let cy = f32::from(rect.bottom());
    let py = f32::from(y) + 0.5;
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    let mut hits = 0u8;
    for (x0, y0, x1, y1) in [(ax, ay, bx, by), (bx, by, cx, cy), (cx, cy, ax, ay)] {
        if let Some(x) = edge_x(py, x0, y0, x1, y1) {
            lo = lo.min(x);
            hi = hi.max(x);
            hits += 1;
        }
    }
    if hits < 2 {
        return None;
    }
    cells_between(lo, hi, rect.x, rect.right() - 1)
}

fn edge_x(py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<f32> {
    let dy = y1 - y0;
    if dy.abs() < 1e-4 {
        return None;
    }
    let t = (py - y0) / dy;
    (0.0..=1.0).contains(&t).then_some(x0 + t * (x1 - x0))
}

fn cells_between(lo: f32, hi: f32, min_x: u16, max_x: u16) -> Option<(u16, u16)> {
    if lo > hi {
        return None;
    }
    let first = (lo - 0.5).ceil().max(f32::from(min_x));
    let last = (hi - 0.5).floor().min(f32::from(max_x));
    if first > last || first < 0.0 {
        return None;
    }
    let start = first as u16;
    let end = (last as u16).saturating_add(1);
    (start < end).then_some((start, end))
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
    let style = if plain() {
        Style::default().add_modifier(Modifier::REVERSED)
    } else {
        Style::default().fg(cell_color(crate::color::BURNT))
    };
    let buf = frame.buffer_mut();
    let x1 = rect.right() - 1;
    let y1 = rect.bottom() - 1;
    for x in rect.x..rect.right() {
        let top = if x == rect.x {
            "┌"
        } else if x == x1 {
            "┐"
        } else {
            "─"
        };
        mark(buf, x, rect.y, style, top);
        if y1 != rect.y {
            let bottom = if x == rect.x {
                "└"
            } else if x == x1 {
                "┘"
            } else {
                "─"
            };
            mark(buf, x, y1, style, bottom);
        }
    }
    for y in rect.y.saturating_add(1)..y1 {
        mark(buf, rect.x, y, style, "│");
        if x1 != rect.x {
            mark(buf, x1, y, style, "│");
        }
    }
}

fn mark(buf: &mut ratatui::buffer::Buffer, x: u16, y: u16, style: Style, glyph: &str) {
    let cell = &mut buf[(x, y)];
    let blank = cell.symbol().trim().is_empty();
    cell.set_style(style);
    if blank {
        cell.set_symbol(glyph);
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

fn ansi16(color: Rgb) -> Color {
    match (color.r, color.g, color.b) {
        (0x17, 0x1B, 0x21) | (0x22, 0x27, 0x2F) => Color::Black,
        (0x34, 0x3B, 0x46) | (0x48, 0x51, 0x5D) => Color::DarkGray,
        (0xD9, 0x78, 0x39) | (0xD5, 0xA1, 0x5F) => Color::LightYellow,
        (0xA9, 0x4E, 0x3B) | (0xD1, 0x7B, 0x70) => Color::LightRed,
        (0x8F, 0x9C, 0xAC) | (0xA5, 0xAD, 0xB9) => Color::Gray,
        (0xE5, 0xE8, 0xEE) => Color::White,
        (0x79, 0xB8, 0x9B) => Color::LightGreen,
        _ => nearest16(color),
    }
}

fn nearest16(color: Rgb) -> Color {
    const SAMPLES: [(u8, u8, u8, Color); 16] = [
        (0, 0, 0, Color::Black),
        (128, 0, 0, Color::Red),
        (0, 128, 0, Color::Green),
        (128, 128, 0, Color::Yellow),
        (0, 0, 128, Color::Blue),
        (128, 0, 128, Color::Magenta),
        (0, 128, 128, Color::Cyan),
        (192, 192, 192, Color::Gray),
        (128, 128, 128, Color::DarkGray),
        (255, 0, 0, Color::LightRed),
        (0, 255, 0, Color::LightGreen),
        (255, 255, 0, Color::LightYellow),
        (0, 0, 255, Color::LightBlue),
        (255, 0, 255, Color::LightMagenta),
        (0, 255, 255, Color::LightCyan),
        (255, 255, 255, Color::White),
    ];
    let mut best = Color::Gray;
    let mut best_d = u32::MAX;
    for (r, g, b, mapped) in SAMPLES {
        let dr = u32::from(color.r.abs_diff(r));
        let dg = u32::from(color.g.abs_diff(g));
        let db = u32::from(color.b.abs_diff(b));
        let dist = dr * dr + dg * dg + db * db;
        if dist < best_d {
            best_d = dist;
            best = mapped;
        }
    }
    best
}

fn ansi256(color: Rgb) -> u8 {
    let spread = color.r.abs_diff(color.g).max(color.g.abs_diff(color.b));
    if spread < 8 {
        if color.r < 8 {
            return 16;
        }
        if color.r > 248 {
            return 231;
        }
        return 232 + ((u16::from(color.r) - 8) / 10) as u8;
    }
    let r = cube(color.r);
    let g = cube(color.g);
    let b = cube(color.b);
    16 + 36 * r + 6 * g + b
}

fn cube(value: u8) -> u8 {
    if value < 48 {
        0
    } else if value < 114 {
        1
    } else {
        u8::try_from((u16::from(value) - 35) / 40).unwrap_or(5)
    }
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

    #[test]
    fn ellipse_covers_center_and_skips_corner() {
        let rect = Rect::new(0, 0, 10, 6);
        let mid = ellipse_span(rect, 3).unwrap();
        assert!(mid.0 < 5 && mid.1 > 5);
        assert!(ellipse_span(rect, 0).is_some());
    }

    #[test]
    fn triangle_is_narrow_at_the_apex() {
        let rect = Rect::new(0, 0, 10, 6);
        let top = triangle_span(rect, 1).unwrap();
        let base = triangle_span(rect, 5).unwrap();
        assert!(top.1 - top.0 < base.1 - base.0);
    }

    #[test]
    fn burnt_orange_stays_distinct_when_quantized() {
        assert_eq!(ansi16(crate::color::BURNT), Color::LightYellow);
        assert_ne!(ansi256(crate::color::BURNT), 16);
        assert_eq!(
            cell_color(crate::color::GRAPHITE),
            Color::Rgb(0x17, 0x1B, 0x21)
        );
    }
}
