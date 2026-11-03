//! Markdown headings become slides. This is the built-in file service beside calendars.

use std::path::Path;

use crate::assets::AssetStore;
use crate::editor::Editor;
use crate::error::Result;
use crate::integrate::cards::{self, Card};
use crate::integrate::{Service, ServiceInfo};

pub struct OutlineService;

impl Service for OutlineService {
    fn info(&self) -> ServiceInfo {
        ServiceInfo {
            id: "outline".to_owned(),
            name: "Markdown outline".to_owned(),
            extensions: vec!["md".to_owned(), "markdown".to_owned()],
        }
    }

    fn import(&self, path: &Path) -> Result<Editor> {
        let text = std::fs::read_to_string(path)?;
        let title = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Outline");
        let project = cards::from_cards(title, cards_from_markdown(&text));
        Ok(Editor::from_loaded(project, AssetStore::default(), None))
    }
}

fn cards_from_markdown(text: &str) -> Vec<Card> {
    let mut cards = Vec::new();
    let mut title = String::new();
    let mut body = String::new();
    let mut started = false;
    for line in text.lines() {
        if let Some(heading) = heading(line) {
            if started {
                cards.push(card(&title, &body));
            }
            title = heading;
            body.clear();
            started = true;
        } else if started {
            if !body.is_empty() {
                body.push('\n');
            }
            body.push_str(line);
        } else if !line.trim().is_empty() {
            title = line.trim().to_owned();
            started = true;
        }
    }
    if started {
        cards.push(card(&title, &body));
    }
    if cards.is_empty() {
        cards.push(Card {
            title: "Outline".to_owned(),
            body: String::new(),
            event: None,
        });
    }
    cards
}

fn heading(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix('#').and_then(|rest| {
        let rest = rest.trim_start_matches('#');
        rest.strip_prefix(' ')
    })?;
    let text = rest.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

fn card(title: &str, body: &str) -> Card {
    Card {
        title: title.to_owned(),
        body: body.trim().to_owned(),
        event: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_become_slides() {
        let cards = cards_from_markdown("# One\n\nBody\n## Two\nMore\n");
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].title, "One");
        assert_eq!(cards[0].body, "Body");
        assert_eq!(cards[1].title, "Two");
        assert_eq!(cards[1].body, "More");
    }
}
