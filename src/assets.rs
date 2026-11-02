//! Image bytes referenced by slide elements.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::element::Crop;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
    Svg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Svg => "svg",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Svg => "image/svg+xml",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetMeta {
    pub id: u64,
    pub name: String,
    pub format: ImageFormat,
    pub file: String,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub meta: AssetMeta,
    pub bytes: Arc<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct AssetStore {
    assets: BTreeMap<u64, Asset>,
}

impl AssetStore {
    pub fn get(&self, id: u64) -> Option<&Asset> {
        self.assets.get(&id)
    }

    pub fn insert(&mut self, asset: Asset) {
        self.assets.insert(asset.meta.id, asset);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Asset> {
        self.assets.values()
    }

    pub fn metas(&self) -> Vec<AssetMeta> {
        self.assets
            .values()
            .map(|asset| asset.meta.clone())
            .collect()
    }
}

pub fn sniff(bytes: &[u8], hint: Option<&str>) -> Result<ImageFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Ok(ImageFormat::Png);
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(ImageFormat::Jpeg);
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Ok(ImageFormat::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(ImageFormat::Webp);
    }
    if looks_like_svg(bytes) {
        return Ok(ImageFormat::Svg);
    }
    match hint.map(|value| value.trim_start_matches('.').to_ascii_lowercase()) {
        Some(ext) if ext == "png" => Ok(ImageFormat::Png),
        Some(ext) if ext == "jpg" || ext == "jpeg" => Ok(ImageFormat::Jpeg),
        Some(ext) if ext == "gif" => Ok(ImageFormat::Gif),
        Some(ext) if ext == "webp" => Ok(ImageFormat::Webp),
        Some(ext) if ext == "svg" => Ok(ImageFormat::Svg),
        _ => Err(Error::Image(
            "unsupported image format (expected PNG, JPEG, GIF, WebP, or SVG)".into(),
        )),
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = bytes.iter().take(256).copied().collect::<Vec<_>>();
    let text = String::from_utf8_lossy(&head)
        .trim_start()
        .to_ascii_lowercase();
    text.starts_with("<svg") || text.starts_with("<?xml") && text.contains("<svg")
}

pub fn load_file(path: &Path, id: u64) -> Result<Asset> {
    let bytes = std::fs::read(path)?;
    let hint = path.extension().and_then(|ext| ext.to_str());
    let format = sniff(&bytes, hint)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("image")
        .to_owned();
    Ok(Asset {
        meta: AssetMeta {
            id,
            file: format!("assets/{id}.{}", format.extension()),
            name,
            format,
        },
        bytes: Arc::new(bytes),
    })
}

/// Crop a decoded raster image. SVG bytes are rasterized by the caller first.
pub fn crop_raster(image: &image::DynamicImage, crop: Crop) -> image::DynamicImage {
    let crop = crop.sanitized();
    let width = image.width().max(1);
    let height = image.height().max(1);
    let left = ((crop.left * width as f32).round() as u32).min(width - 1);
    let top = ((crop.top * height as f32).round() as u32).min(height - 1);
    let right = ((crop.right * width as f32).round() as u32).min(width - left - 1);
    let bottom = ((crop.bottom * height as f32).round() as u32).min(height - top - 1);
    let crop_w = width - left - right;
    let crop_h = height - top - bottom;
    image.crop_imm(left, top, crop_w.max(1), crop_h.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_recognizes_common_signatures() {
        assert_eq!(sniff(b"\x89PNG\r\n", None).unwrap(), ImageFormat::Png);
        assert_eq!(
            sniff(&[0xFF, 0xD8, 0xFF, 0x00], None).unwrap(),
            ImageFormat::Jpeg
        );
        assert_eq!(sniff(b"GIF89a", None).unwrap(), ImageFormat::Gif);
        assert_eq!(
            sniff(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>", None).unwrap(),
            ImageFormat::Svg
        );
        assert!(sniff(b"not an image", None).is_err());
    }
}
