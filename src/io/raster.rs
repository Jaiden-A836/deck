//! Rasterize slides and SVG assets with resvg. System fonts are loaded from
//! known files so export does not require fontconfig.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::assets::{crop_raster, Asset, ImageFormat};
use crate::error::{Error, Result};
use crate::io::svg;
use crate::model::element::Crop;
use crate::model::project::Project;
use crate::model::slide::Slide;

pub fn slide_png(
    project: &Project,
    assets: &crate::assets::AssetStore,
    slide: &Slide,
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    let image = slide_image(project, assets, slide, width, height)?;
    let mut bytes = Vec::new();
    image.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    Ok(bytes)
}

pub fn slide_image(
    project: &Project,
    assets: &crate::assets::AssetStore,
    slide: &Slide,
    width: u32,
    height: u32,
) -> Result<image::DynamicImage> {
    let markup = svg::slide_svg(project, assets, slide, width.max(1), height.max(1))?;
    rasterize_svg(&markup, width.max(1), height.max(1))
}

pub fn asset_png(asset: &Asset, crop: Crop) -> Result<Vec<u8>> {
    let image = decode_asset(asset, crop)?;
    let mut bytes = Vec::new();
    image.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    Ok(bytes)
}

pub fn decode_asset(asset: &Asset, crop: Crop) -> Result<image::DynamicImage> {
    let image = match asset.meta.format {
        ImageFormat::Svg => rasterize_svg_bytes(&asset.bytes, 1600)?,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::Webp => {
            image::load_from_memory(&asset.bytes)?
        }
    };
    Ok(crop_raster(&image, crop))
}

pub fn rasterize_svg_bytes(bytes: &[u8], max_width: u32) -> Result<image::DynamicImage> {
    let text = std::str::from_utf8(bytes).map_err(|error| Error::Image(error.to_string()))?;
    rasterize_svg(text, max_width, max_width)
}

fn rasterize_svg(markup: &str, width: u32, height: u32) -> Result<image::DynamicImage> {
    let options = usvg::Options {
        fontdb: font_db(),
        font_family: export_font_family(),
        ..usvg::Options::default()
    };
    let tree =
        usvg::Tree::from_str(markup, &options).map_err(|error| Error::Export(error.to_string()))?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| Error::Export("could not allocate slide image".into()))?;
    let source = tree.size();
    let sx = width as f32 / source.width();
    let sy = height as f32 / source.height();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    let data = pixmap.take();
    let buffer = image::RgbaImage::from_raw(width, height, data)
        .ok_or_else(|| Error::Export("raster buffer size mismatch".into()))?;
    Ok(image::DynamicImage::ImageRgba8(buffer))
}

pub fn export_font_family() -> String {
    font_family().clone()
}

fn font_family() -> &'static String {
    static FAMILY: OnceLock<String> = OnceLock::new();
    FAMILY.get_or_init(load_family_name)
}

fn load_family_name() -> String {
    let db = font_db();
    let mut name = "sans-serif".to_owned();
    if let Some(face) = db.faces().next() {
        if let Some((family, _)) = face.families.first() {
            name = family.clone();
        }
    }
    name
}

fn font_db() -> Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        if let Some(path) = std::env::var_os("DECK_FONT") {
            let _ = db.load_font_file(PathBuf::from(path));
        }
        for path in font_candidates() {
            let _ = db.load_font_file(path);
        }
        Arc::new(db)
    })
    .clone()
}

fn font_candidates() -> Vec<PathBuf> {
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::AssetStore;
    use crate::model::project::Project;

    #[test]
    fn png_export_is_a_png() {
        let project = Project::default();
        let bytes = slide_png(
            &project,
            &AssetStore::default(),
            &project.slides[0],
            160,
            90,
        )
        .unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
