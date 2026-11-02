//! Slide layouts insert placeholder elements. Applying a layout replaces the
//! slide's elements; undo restores the previous content.

use serde::{Deserialize, Serialize};

use crate::geom::NormRect;
use crate::model::element::{Align, Element, ElementBody, TextStyle};
use crate::model::slide::Slide;
use crate::model::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutKind {
    Blank,
    Title,
    TitleBody,
    TwoColumn,
    Section,
    ImageCaption,
}

impl LayoutKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Title => "Title",
            Self::TitleBody => "Title and body",
            Self::TwoColumn => "Two columns",
            Self::Section => "Section",
            Self::ImageCaption => "Image and caption",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Blank => Self::Title,
            Self::Title => Self::TitleBody,
            Self::TitleBody => Self::TwoColumn,
            Self::TwoColumn => Self::Section,
            Self::Section => Self::ImageCaption,
            Self::ImageCaption => Self::Blank,
        }
    }
}

fn push_text(
    slide: &mut Slide,
    next_id: &mut u64,
    frame: NormRect,
    content: &str,
    size: f32,
    align: Align,
    color: crate::color::Rgb,
) {
    let id = *next_id;
    *next_id += 1;
    slide.elements.push(Element {
        id,
        frame,
        body: ElementBody::Text {
            content: content.to_owned(),
            style: TextStyle {
                size,
                bold: size >= 40.0,
                italic: false,
                align,
                color,
            },
        },
    });
}

pub fn apply(slide: &mut Slide, theme: &Theme, next_id: &mut u64) {
    slide.elements.clear();
    match slide.layout {
        LayoutKind::Blank => {}
        LayoutKind::Title => {
            push_text(
                slide,
                next_id,
                NormRect::new(0.08, 0.32, 0.84, 0.18),
                "Title",
                60.0,
                Align::Center,
                theme.title,
            );
            push_text(
                slide,
                next_id,
                NormRect::new(0.14, 0.54, 0.72, 0.12),
                "Subtitle",
                28.0,
                Align::Center,
                theme.body,
            );
        }
        LayoutKind::TitleBody => {
            push_text(
                slide,
                next_id,
                NormRect::new(0.06, 0.06, 0.88, 0.16),
                "Title",
                48.0,
                Align::Left,
                theme.title,
            );
            push_text(
                slide,
                next_id,
                NormRect::new(0.06, 0.28, 0.88, 0.62),
                "Body",
                28.0,
                Align::Left,
                theme.body,
            );
        }
        LayoutKind::TwoColumn => {
            push_text(
                slide,
                next_id,
                NormRect::new(0.06, 0.06, 0.88, 0.14),
                "Title",
                44.0,
                Align::Left,
                theme.title,
            );
            push_text(
                slide,
                next_id,
                NormRect::new(0.06, 0.26, 0.42, 0.64),
                "Left column",
                26.0,
                Align::Left,
                theme.body,
            );
            push_text(
                slide,
                next_id,
                NormRect::new(0.52, 0.26, 0.42, 0.64),
                "Right column",
                26.0,
                Align::Left,
                theme.body,
            );
        }
        LayoutKind::Section => {
            let id = *next_id;
            *next_id += 1;
            slide.elements.push(Element {
                id,
                frame: NormRect::new(0.0, 0.0, 0.025, 1.0),
                body: ElementBody::Shape {
                    kind: crate::model::element::ShapeKind::Rectangle,
                    fill: theme.accent,
                    stroke: None,
                },
            });
            push_text(
                slide,
                next_id,
                NormRect::new(0.1, 0.38, 0.8, 0.18),
                "Section",
                56.0,
                Align::Left,
                theme.title,
            );
        }
        LayoutKind::ImageCaption => {
            push_text(
                slide,
                next_id,
                NormRect::new(0.08, 0.78, 0.84, 0.14),
                "Caption",
                26.0,
                Align::Center,
                theme.body,
            );
        }
    }
}
