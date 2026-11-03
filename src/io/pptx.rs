//! PowerPoint import and export through the `pptx` crate.
//!
//! Text, basic shapes, pictures, crops, and slide size are transferred.
//! Charts, tables, animations, SmartArt, and master styling are left behind.

use pptx::dml::color::ColorFormat;
use pptx::dml::fill::FillFormat;
use pptx::dml::line::LineFormat;
use pptx::enums::preset_geometry::PresetGeometry;
use pptx::enums::text::PpParagraphAlignment;
use pptx::media::Image;
const IMAGE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
use pptx::opc::pack_uri::PackURI;
use pptx::presentation::Presentation;
use pptx::shapes::autoshape::AutoShape;
use pptx::shapes::shapetree::ShapeTree;
use pptx::shapes::Shape;
use pptx::text::font::RgbColor;
use pptx::text::TextFrame;
use pptx::units::{Emu, ShapeId};
use pptx::WriteXml;

use crate::assets::{sniff, Asset, AssetMeta, AssetStore, ImageFormat};
use crate::color::Rgb;
use crate::error::{Error, Result};
use crate::geom::NormRect;
use crate::io::raster;
use crate::model::element::{Align, Crop, Element, ElementBody, ShapeKind, TextStyle};
use crate::model::layout::LayoutKind;
use crate::model::project::Project;
use crate::model::slide::{Background, Slide};

const SLIDE_CX: i64 = 12_192_000;
const SLIDE_CY: i64 = 6_858_000;

pub fn export(project: &Project, assets: &AssetStore) -> Result<Vec<u8>> {
    let mut prs = Presentation::new().map_err(|error| Error::Pptx(error.to_string()))?;
    prs.set_slide_width(SLIDE_CX)
        .map_err(|error| Error::Pptx(error.to_string()))?;
    prs.set_slide_height(SLIDE_CY)
        .map_err(|error| Error::Pptx(error.to_string()))?;
    let layouts = prs
        .slide_layouts()
        .map_err(|error| Error::Pptx(error.to_string()))?;
    if layouts.is_empty() {
        return Err(Error::Pptx(
            "presentation template has no slide layouts".into(),
        ));
    }
    let layout = layouts
        .iter()
        .find(|item| item.name.to_ascii_lowercase().contains("blank"))
        .unwrap_or(&layouts[layouts.len() - 1])
        .clone();

    for slide in &project.slides {
        let slide_ref = prs
            .add_slide(&layout)
            .map_err(|error| Error::Pptx(error.to_string()))?;
        let mut xml = prs
            .slide_xml(&slide_ref)
            .map_err(|error| Error::Pptx(error.to_string()))?
            .to_vec();
        let background = match slide.background {
            Background::Theme => project.theme().background,
            Background::Solid { color } => color,
        };
        xml = push_shape(&xml, background_shape(background)?)?;
        for element in &slide.elements {
            let (left, top, width, height) = emu_box(element.frame);
            match &element.body {
                ElementBody::Text { content, style } => {
                    xml = push_shape(&xml, text_shape(content, style, left, top, width, height)?)?;
                }
                ElementBody::Shape { kind, fill, stroke } => {
                    xml = push_shape(
                        &xml,
                        geometry_shape(*kind, *fill, *stroke, left, top, width, height)?,
                    )?;
                }
                ElementBody::Image { asset_id, crop } => {
                    let Some(asset) = assets.get(*asset_id) else {
                        continue;
                    };
                    let png = raster::asset_png(asset, *crop)?;
                    let image = Image::from_bytes(png, "image/png");
                    let partname = prs
                        .add_image(&image)
                        .map_err(|error| Error::Pptx(error.to_string()))?;
                    let pack =
                        PackURI::new(partname).map_err(|error| Error::Pptx(error.to_string()))?;
                    let target = pack.relative_ref(slide_ref.partname.base_uri());
                    let relation = {
                        let package = prs.package_mut();
                        let part = package.part_mut(&slide_ref.partname).ok_or_else(|| {
                            Error::Pptx("slide part disappeared while adding an image".into())
                        })?;
                        part.rels.add_relationship(IMAGE_REL, &target, false)
                    };
                    xml = ShapeTree::add_picture(&xml, &relation, left, top, width, height)
                        .map_err(|error| Error::Pptx(error.to_string()))?;
                }
                ElementBody::Media {
                    kind,
                    label,
                    source,
                } => {
                    let content = format!("{}: {label}\n{source}", kind.label());
                    let style = TextStyle {
                        size: 18.0,
                        bold: false,
                        italic: false,
                        align: Align::Left,
                        color: project.theme().body,
                    };
                    xml = push_shape(
                        &xml,
                        text_shape(&content, &style, left, top, width, height)?,
                    )?;
                }
            }
        }
        *prs.slide_xml_mut(&slide_ref)
            .map_err(|error| Error::Pptx(error.to_string()))? = xml;
    }
    prs.to_bytes()
        .map_err(|error| Error::Pptx(error.to_string()))
}

pub fn import(bytes: &[u8]) -> Result<(Project, AssetStore)> {
    let mut prs =
        Presentation::from_bytes(bytes).map_err(|error| Error::Pptx(error.to_string()))?;
    let (slide_w, slide_h) = prs
        .slide_size()
        .map_err(|error| Error::Pptx(error.to_string()))?
        .unwrap_or((SLIDE_CX, SLIDE_CY));
    let count = prs
        .slide_count()
        .map_err(|error| Error::Pptx(error.to_string()))?;
    let mut project = Project {
        title: "Imported deck".to_owned(),
        theme_id: crate::model::theme::DEFAULT_ID.to_owned(),
        theme_pack: None,
        next_id: 1,
        slides: Vec::new(),
    };
    let mut assets = AssetStore::default();
    if let Ok(props) = prs.core_properties() {
        if !props.title().is_empty() {
            project.title = props.title().to_owned();
        }
    }
    for index in 0..count {
        let slide_ref = prs
            .slides_get(index)
            .map_err(|error| Error::Pptx(error.to_string()))?;
        let xml = prs
            .slide_xml(&slide_ref)
            .map_err(|error| Error::Pptx(error.to_string()))?
            .to_vec();
        let tree =
            ShapeTree::from_slide_xml(&xml).map_err(|error| Error::Pptx(error.to_string()))?;
        let mut slide = Slide {
            id: project.alloc_id(),
            layout: LayoutKind::Blank,
            background: Background::Theme,
            elements: Vec::new(),
            event: None,
        };
        for shape in tree.iter() {
            match shape {
                Shape::AutoShape(auto) => {
                    import_autoshape(&mut project, &mut slide, auto, slide_w, slide_h);
                }
                Shape::Picture(picture) => {
                    if picture.placeholder.is_some() {
                        continue;
                    }
                    let Some(relation) = picture.image_r_id.as_deref() else {
                        continue;
                    };
                    let blob = image_blob(&mut prs, &slide_ref.partname, relation)?;
                    if blob.is_empty() {
                        continue;
                    }
                    let format = sniff(&blob, None).unwrap_or(ImageFormat::Png);
                    let asset_id = project.alloc_id();
                    assets.insert(Asset {
                        meta: AssetMeta {
                            id: asset_id,
                            name: format!("image-{asset_id}.{}", format.extension()),
                            format,
                            file: format!("assets/{asset_id}.{}", format.extension()),
                        },
                        bytes: std::sync::Arc::new(blob),
                    });
                    let frame = norm_rect(
                        picture.left.0,
                        picture.top.0,
                        picture.width.0,
                        picture.height.0,
                        slide_w,
                        slide_h,
                    );
                    slide.elements.push(Element {
                        id: project.alloc_id(),
                        frame,
                        body: ElementBody::Image {
                            asset_id,
                            crop: Crop {
                                left: picture.crop_left as f32,
                                top: picture.crop_top as f32,
                                right: picture.crop_right as f32,
                                bottom: picture.crop_bottom as f32,
                            }
                            .sanitized(),
                        },
                    });
                }
                _ => {}
            }
        }
        project.slides.push(slide);
    }
    project.normalize();
    Ok((project, assets))
}

fn image_blob(prs: &mut Presentation, slide_part: &PackURI, relation: &str) -> Result<Vec<u8>> {
    let package = prs.package_mut();
    let target = {
        let slide = package
            .part(slide_part)
            .ok_or_else(|| Error::Pptx("missing slide part".into()))?;
        slide
            .related_partname(relation)
            .map_err(|error| Error::Pptx(error.to_string()))?
    };
    let image = package
        .part(&target)
        .ok_or_else(|| Error::Pptx(format!("missing image part {relation}")))?;
    Ok(image.blob.clone())
}

fn import_autoshape(
    project: &mut Project,
    slide: &mut Slide,
    auto: &AutoShape,
    slide_w: i64,
    slide_h: i64,
) {
    if auto.placeholder.is_some()
        && auto
            .text_frame()
            .is_none_or(|frame| frame.text().trim().is_empty())
    {
        return;
    }
    let frame = norm_rect(
        auto.left.0,
        auto.top.0,
        auto.width.0,
        auto.height.0,
        slide_w,
        slide_h,
    );
    let text = auto.text_frame().map(TextFrame::text).unwrap_or_default();
    let covers_slide = frame.w > 0.95 && frame.h > 0.95 && text.trim().is_empty();
    if covers_slide {
        if let Some(color) = fill_rgb(auto.fill.as_ref()) {
            slide.background = Background::Solid { color };
        }
        return;
    }
    if !text.trim().is_empty() {
        let style = text_style(auto, &project.theme());
        slide.elements.push(Element {
            id: project.alloc_id(),
            frame,
            body: ElementBody::Text {
                content: text,
                style,
            },
        });
        return;
    }
    if auto.placeholder.is_some() {
        return;
    }
    let kind = match auto.prst_geom {
        Some(PresetGeometry::Ellipse) => ShapeKind::Ellipse,
        Some(PresetGeometry::Triangle) => ShapeKind::Triangle,
        _ => ShapeKind::Rectangle,
    };
    let fill = fill_rgb(auto.fill.as_ref()).unwrap_or(project.theme().accent);
    slide.elements.push(Element {
        id: project.alloc_id(),
        frame,
        body: ElementBody::Shape {
            kind,
            fill,
            stroke: None,
        },
    });
}

fn text_style(auto: &AutoShape, theme: &crate::model::theme::Theme) -> TextStyle {
    let mut style = TextStyle {
        size: 28.0,
        bold: false,
        italic: false,
        align: Align::Left,
        color: theme.title,
    };
    let Some(frame) = auto.text_frame() else {
        return style;
    };
    if let Some(paragraph) = frame.paragraphs().first() {
        style.align = match paragraph.alignment {
            Some(PpParagraphAlignment::Center) => Align::Center,
            Some(PpParagraphAlignment::Right) => Align::Right,
            _ => Align::Left,
        };
        if let Some(run) = paragraph.runs().first() {
            let font = run.font();
            if let Some(size) = font.size {
                style.size = (size as f32 / 72.0 * 1080.0 / 7.5).clamp(12.0, 120.0);
            }
            style.bold = font.bold.unwrap_or(false);
            style.italic = font.italic.unwrap_or(false);
            if let Some(color) = font.color {
                style.color = Rgb::new(color.r, color.g, color.b);
            }
        }
    }
    style
}

fn fill_rgb(fill: Option<&FillFormat>) -> Option<Rgb> {
    match fill {
        Some(FillFormat::Solid(solid)) => match solid.color {
            ColorFormat::Rgb(color) => Some(Rgb::new(color.r, color.g, color.b)),
            _ => None,
        },
        _ => None,
    }
}

fn background_shape(color: Rgb) -> Result<String> {
    geometry_shape(
        ShapeKind::Rectangle,
        color,
        None,
        Emu(0),
        Emu(0),
        Emu(SLIDE_CX),
        Emu(SLIDE_CY),
    )
}

fn geometry_shape(
    kind: ShapeKind,
    fill: Rgb,
    stroke: Option<Rgb>,
    left: Emu,
    top: Emu,
    width: Emu,
    height: Emu,
) -> Result<String> {
    let preset = match kind {
        ShapeKind::Rectangle => PresetGeometry::Rect,
        ShapeKind::Ellipse => PresetGeometry::Ellipse,
        ShapeKind::Triangle => PresetGeometry::Triangle,
    };
    let mut shape = AutoShape::with_geometry(ShapeId(1), "Shape", left, top, width, height, preset);
    shape.set_fill(FillFormat::solid(ColorFormat::rgb(fill.r, fill.g, fill.b)));
    if let Some(stroke) = stroke {
        shape.set_line(LineFormat::solid(
            ColorFormat::rgb(stroke.r, stroke.g, stroke.b),
            Emu(12700),
        ));
    }
    Ok(shape.to_xml_string())
}

fn text_shape(
    content: &str,
    style: &TextStyle,
    left: Emu,
    top: Emu,
    width: Emu,
    height: Emu,
) -> Result<String> {
    let mut shape = AutoShape::textbox(ShapeId(1), "Text", left, top, width, height);
    let mut frame = TextFrame::new();
    frame.set_text(content);
    let points = f64::from(style.size) / 1080.0 * 7.5 * 72.0;
    let align = match style.align {
        Align::Left => PpParagraphAlignment::Left,
        Align::Center => PpParagraphAlignment::Center,
        Align::Right => PpParagraphAlignment::Right,
    };
    for paragraph in frame.paragraphs_mut() {
        paragraph.alignment = Some(align);
        for run in paragraph.runs_mut() {
            let font = run.font_mut();
            font.size = Some(points.max(1.0));
            font.bold = Some(style.bold);
            font.italic = Some(style.italic);
            font.color = Some(RgbColor::new(style.color.r, style.color.g, style.color.b));
        }
    }
    shape.text_frame = Some(frame);
    Ok(shape.to_xml_string())
}

fn push_shape(xml: &[u8], shape_xml: String) -> Result<Vec<u8>> {
    let mut shape_xml = shape_xml;
    let id = next_shape_id(xml)?;
    shape_xml = shape_xml.replacen(r#"id="1""#, &format!(r#"id="{id}""#), 1);
    insert_shape(xml, &shape_xml)
}

fn next_shape_id(xml: &[u8]) -> Result<u32> {
    let tree = ShapeTree::from_slide_xml(xml).map_err(|error| Error::Pptx(error.to_string()))?;
    Ok(tree.max_shape_id().0.saturating_add(1).max(2))
}

fn insert_shape(slide_xml: &[u8], shape_xml: &str) -> Result<Vec<u8>> {
    let slide = String::from_utf8_lossy(slide_xml);
    let pos = slide
        .rfind("</p:spTree>")
        .ok_or_else(|| Error::Pptx("slide XML has no shape tree".into()))?;
    let mut updated = String::with_capacity(slide.len() + shape_xml.len());
    updated.push_str(&slide[..pos]);
    updated.push_str(shape_xml);
    updated.push_str(&slide[pos..]);
    Ok(updated.into_bytes())
}

fn emu_box(frame: NormRect) -> (Emu, Emu, Emu, Emu) {
    let x = (frame.x * SLIDE_CX as f32).round() as i64;
    let y = (frame.y * SLIDE_CY as f32).round() as i64;
    let w = (frame.w * SLIDE_CX as f32).round().max(1.0) as i64;
    let h = (frame.h * SLIDE_CY as f32).round().max(1.0) as i64;
    (Emu(x), Emu(y), Emu(w), Emu(h))
}

fn norm_rect(x: i64, y: i64, w: i64, h: i64, slide_w: i64, slide_h: i64) -> NormRect {
    let sw = slide_w.max(1) as f32;
    let sh = slide_h.max(1) as f32;
    NormRect::new(x as f32 / sw, y as f32 / sh, w as f32 / sw, h as f32 / sh).clamp_min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::Project;

    #[test]
    fn pptx_round_trip_keeps_text() {
        let project = Project::default();
        let bytes = export(&project, &AssetStore::default()).unwrap();
        assert!(bytes.starts_with(b"PK"));
        let (loaded, _) = import(&bytes).unwrap();
        let text = loaded.slides[0]
            .elements
            .iter()
            .find_map(Element::text_content)
            .unwrap_or("");
        assert!(text.contains("Untitled deck"));
    }
}
