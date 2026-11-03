//! Slide to SVG. Raster images are embedded as PNG data URIs so crops stay portable.

use base64::Engine;

use crate::assets::AssetStore;
use crate::color::Rgb;
use crate::error::Result;
use crate::model::element::{Align, ElementBody, ShapeKind};
use crate::model::project::Project;
use crate::model::slide::{Background, Slide};

pub fn slide_svg(
    project: &Project,
    assets: &AssetStore,
    slide: &Slide,
    width: u32,
    height: u32,
) -> Result<String> {
    let mut body = String::new();
    let background = match slide.background {
        Background::Theme => project.theme().background,
        Background::Solid { color } => color,
    };
    body.push_str(&format!(
        r#"<rect width="{width}" height="{height}" fill="{}"/>"#,
        background.to_hex()
    ));
    for element in &slide.elements {
        let x = element.frame.x * width as f32;
        let y = element.frame.y * height as f32;
        let w = element.frame.w * width as f32;
        let h = element.frame.h * height as f32;
        match &element.body {
            ElementBody::Shape { kind, fill, stroke } => {
                body.push_str(&shape_svg(*kind, x, y, w, h, *fill, *stroke));
            }
            ElementBody::Text { content, style } => {
                body.push_str(&text_svg(content, x, y, w, h, style, height));
            }
            ElementBody::Image { asset_id, crop } => {
                if let Some(href) = image_href(assets, *asset_id, *crop)? {
                    body.push_str(&format!(
                        r#"<image href="{href}" x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet"/>"#
                    ));
                }
            }
            ElementBody::Media {
                kind,
                label,
                source,
            } => {
                body.push_str(&format!(
                    r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#343B46"/>"##
                ));
                let content = format!("{}: {label}\n{source}", kind.label());
                let style = crate::model::element::TextStyle {
                    size: 24.0,
                    bold: false,
                    italic: false,
                    align: Align::Left,
                    color: crate::color::STEEL,
                };
                body.push_str(&text_svg(&content, x, y, w, h, &style, height));
            }
        }
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{body}</svg>"#
    ))
}

fn shape_svg(
    kind: ShapeKind,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: Rgb,
    stroke: Option<Rgb>,
) -> String {
    let stroke_attr = stroke
        .map(|color| format!(r#" stroke="{}" stroke-width="2""#, color.to_hex()))
        .unwrap_or_default();
    match kind {
        ShapeKind::Rectangle => format!(
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{}"{stroke_attr}/>"#,
            fill.to_hex()
        ),
        ShapeKind::Ellipse => format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}"{stroke_attr}/>"#,
            x + w / 2.0,
            y + h / 2.0,
            w / 2.0,
            h / 2.0,
            fill.to_hex()
        ),
        ShapeKind::Triangle => format!(
            r#"<polygon points="{},{} {},{} {},{}" fill="{}"{stroke_attr}/>"#,
            x + w / 2.0,
            y,
            x + w,
            y + h,
            x,
            y + h,
            fill.to_hex()
        ),
    }
}

fn text_svg(
    content: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: &crate::model::element::TextStyle,
    slide_h: u32,
) -> String {
    let size = style.size * (slide_h as f32 / 1080.0);
    let anchor = match style.align {
        Align::Left => "start",
        Align::Center => "middle",
        Align::Right => "end",
    };
    let tx = match style.align {
        Align::Left => x,
        Align::Center => x + w / 2.0,
        Align::Right => x + w,
    };
    let weight = if style.bold { "700" } else { "400" };
    let italic = if style.italic {
        r#" font-style="italic""#
    } else {
        ""
    };
    let family = crate::io::raster::export_font_family();
    let mut tspans = String::new();
    let line_h = size * 1.25;
    for (index, line) in content.lines().enumerate() {
        let ly = y + size + index as f32 * line_h;
        if ly > y + h + size {
            break;
        }
        tspans.push_str(&format!(
            r#"<tspan x="{tx}" y="{ly}">{}</tspan>"#,
            escape(line)
        ));
    }
    format!(
        r#"<text font-family="{family}" font-size="{size}" font-weight="{weight}" fill="{}" text-anchor="{anchor}"{italic}>{tspans}</text>"#,
        style.color.to_hex()
    )
}

fn image_href(
    assets: &AssetStore,
    id: u64,
    crop: crate::model::element::Crop,
) -> Result<Option<String>> {
    let Some(asset) = assets.get(id) else {
        return Ok(None);
    };
    let png = crate::io::raster::asset_png(asset, crop)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Ok(Some(format!("data:image/png;base64,{encoded}")))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::Project;

    #[test]
    fn svg_contains_slide_text() {
        let project = Project::default();
        let svg = slide_svg(
            &project,
            &AssetStore::default(),
            &project.slides[0],
            320,
            180,
        )
        .unwrap();
        assert!(svg.contains("Untitled deck"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("#171B21") || svg.contains("#171b21"));
    }
}
