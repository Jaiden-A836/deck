//! Versioned Deck document. Asset bytes live beside this struct, not inside it.

use serde::{Deserialize, Serialize};

use crate::model::slide::Slide;
use crate::model::theme::{self, Theme};

pub const FORMAT_NAME: &str = "deck";
pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub theme_id: String,
    pub next_id: u64,
    pub slides: Vec<Slide>,
}

impl Project {
    pub fn theme(&self) -> &'static Theme {
        theme::theme_by_id(&self.theme_id)
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// Make ids and the theme id safe to edit after a file is loaded.
    pub fn normalize(&mut self) {
        let mut max_id = 0u64;
        for slide in &self.slides {
            max_id = max_id.max(slide.id);
            for element in &slide.elements {
                max_id = max_id.max(element.id);
            }
        }
        if self.next_id <= max_id {
            self.next_id = max_id + 1;
        }
        if theme::themes()
            .iter()
            .all(|theme| theme.id != self.theme_id)
        {
            self.theme_id = theme::INDUSTRIAL.id.to_owned();
        }
        if self.slides.is_empty() {
            let mut slide = Slide {
                id: self.alloc_id(),
                layout: crate::model::layout::LayoutKind::Title,
                background: crate::model::slide::Background::Theme,
                elements: Vec::new(),
            };
            let theme = theme::theme_by_id(&self.theme_id);
            crate::model::layout::apply(&mut slide, theme, &mut self.next_id);
            self.slides.push(slide);
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        let mut project = Self {
            title: "Untitled deck".to_owned(),
            theme_id: theme::INDUSTRIAL.id.to_owned(),
            next_id: 1,
            slides: Vec::new(),
        };
        let slide_id = project.alloc_id();
        let mut slide = Slide {
            id: slide_id,
            layout: crate::model::layout::LayoutKind::Title,
            background: crate::model::slide::Background::Theme,
            elements: Vec::new(),
        };
        crate::model::layout::apply(&mut slide, project.theme(), &mut project.next_id);
        if let Some(element) = slide.elements.first_mut() {
            if let crate::model::element::ElementBody::Text { content, .. } = &mut element.body {
                *content = "Untitled deck".to_owned();
            }
        }
        project.slides.push(slide);
        project
    }
}
