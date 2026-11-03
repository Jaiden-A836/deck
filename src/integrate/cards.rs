//! Build a project from title and body cards.

use crate::model::layout::{self, LayoutKind};
use crate::model::project::Project;
use crate::model::schedule::Schedule;
use crate::model::slide::{Background, Slide};

pub struct Card {
    pub title: String,
    pub body: String,
    pub event: Option<Schedule>,
}

pub fn from_cards(title: &str, cards: Vec<Card>) -> Project {
    let mut project = Project {
        title: title.to_owned(),
        ..Project::default()
    };
    project.slides.clear();
    project.next_id = 1;
    if cards.is_empty() {
        project.normalize();
        return project;
    }
    for card in cards {
        let mut slide = Slide {
            id: project.alloc_id(),
            layout: LayoutKind::TitleBody,
            background: Background::Theme,
            elements: Vec::new(),
            event: card.event,
        };
        let theme = project.theme();
        layout::apply(&mut slide, &theme, &mut project.next_id);
        set_text(&mut slide, 0, &card.title);
        set_text(&mut slide, 1, &card.body);
        project.slides.push(slide);
    }
    project
}

fn set_text(slide: &mut Slide, index: usize, content: &str) {
    let Some(element) = slide.elements.get_mut(index) else {
        return;
    };
    if let crate::model::element::ElementBody::Text { content: slot, .. } = &mut element.body {
        *slot = content.to_owned();
    }
}
