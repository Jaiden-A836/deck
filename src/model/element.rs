//! Elements placed on a slide.

use serde::{Deserialize, Serialize};

use crate::color::Rgb;
use crate::geom::NormRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Align {
    pub fn next(self) -> Self {
        match self {
            Self::Left => Self::Center,
            Self::Center => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rectangle,
    Ellipse,
    Triangle,
}

impl ShapeKind {
    pub fn next(self) -> Self {
        match self {
            Self::Rectangle => Self::Ellipse,
            Self::Ellipse => Self::Triangle,
            Self::Triangle => Self::Rectangle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Triangle => "Triangle",
        }
    }
}

/// Insets into the source image, as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        }
    }
}

impl Crop {
    pub fn sanitized(self) -> Self {
        let mut crop = self;
        crop.left = crop.left.clamp(0.0, 0.9);
        crop.top = crop.top.clamp(0.0, 0.9);
        crop.right = crop.right.clamp(0.0, 0.9);
        crop.bottom = crop.bottom.clamp(0.0, 0.9);
        if crop.left + crop.right > 0.9 {
            let scale = 0.9 / (crop.left + crop.right);
            crop.left *= scale;
            crop.right *= scale;
        }
        if crop.top + crop.bottom > 0.9 {
            let scale = 0.9 / (crop.top + crop.bottom);
            crop.top *= scale;
            crop.bottom *= scale;
        }
        crop
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub align: Align,
    pub color: Rgb,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ElementBody {
    Text {
        content: String,
        style: TextStyle,
    },
    Image {
        asset_id: u64,
        crop: Crop,
    },
    Shape {
        kind: ShapeKind,
        fill: Rgb,
        stroke: Option<Rgb>,
    },
    Media {
        kind: MediaKind,
        label: String,
        source: String,
    },
}

/// Linked audio, video, or other file. Bytes stay outside the `.deck` package.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Audio,
    Video,
    File,
}

impl MediaKind {
    pub fn from_path(path: &std::path::Path) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref()
        {
            Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus") => Self::Audio,
            Some("mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v") => Self::Video,
            _ => Self::File,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::File => "File",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: u64,
    pub frame: NormRect,
    pub body: ElementBody,
}

impl Element {
    pub fn text_content(&self) -> Option<&str> {
        match &self.body {
            ElementBody::Text { content, .. } => Some(content),
            _ => None,
        }
    }
}
