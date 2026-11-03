//! A single slide.

use serde::{Deserialize, Serialize};

use crate::color::Rgb;
use crate::model::element::Element;
use crate::model::layout::LayoutKind;
use crate::model::schedule::Schedule;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Background {
    Theme,
    Solid { color: Rgb },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub id: u64,
    pub layout: LayoutKind,
    pub background: Background,
    pub elements: Vec<Element>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Schedule>,
}

impl Slide {
    pub fn element(&self, id: u64) -> Option<&Element> {
        self.elements.iter().find(|element| element.id == id)
    }

    pub fn element_mut(&mut self, id: u64) -> Option<&mut Element> {
        self.elements.iter_mut().find(|element| element.id == id)
    }

    /// Top-most element containing the point. Later elements paint above earlier ones.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<u64> {
        self.elements
            .iter()
            .rev()
            .find(|element| element.frame.contains(x, y))
            .map(|element| element.id)
    }
}

pub fn slide_label(slide: &Slide, number: usize) -> String {
    if let Some(text) = slide.elements.iter().find_map(Element::text_content) {
        let line = text.lines().next().unwrap_or("").trim();
        if !line.is_empty() {
            return truncate(line, 18);
        }
    }
    format!("Slide {number}")
}

fn truncate(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index + 1 >= max && text.chars().count() > max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
