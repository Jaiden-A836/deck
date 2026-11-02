//! Built-in slide themes. Industrial Forge is the default.

use crate::color::{Rgb, BURNT, GRAPHITE, RUST, SLATE, STEEL, WARM};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub background: Rgb,
    pub title: Rgb,
    pub body: Rgb,
    pub accent: Rgb,
    pub shape: Rgb,
}

pub const INDUSTRIAL: Theme = Theme {
    id: "industrial",
    name: "Industrial Forge",
    background: GRAPHITE,
    title: WARM,
    body: STEEL,
    accent: BURNT,
    shape: RUST,
};

pub const PAPER: Theme = Theme {
    id: "paper",
    name: "Paper",
    background: WARM,
    title: GRAPHITE,
    body: SLATE,
    accent: BURNT,
    shape: RUST,
};

pub const NIGHT: Theme = Theme {
    id: "night",
    name: "Night",
    background: Rgb::new(0x0E, 0x11, 0x16),
    title: WARM,
    body: STEEL,
    accent: BURNT,
    shape: SLATE,
};

pub const SLATE_THEME: Theme = Theme {
    id: "slate",
    name: "Slate",
    background: SLATE,
    title: WARM,
    body: GRAPHITE,
    accent: BURNT,
    shape: RUST,
};

const THEMES: &[Theme] = &[INDUSTRIAL, PAPER, NIGHT, SLATE_THEME];

pub fn theme_by_id(id: &str) -> &'static Theme {
    THEMES
        .iter()
        .find(|theme| theme.id == id)
        .unwrap_or(&INDUSTRIAL)
}

pub fn themes() -> &'static [Theme] {
    THEMES
}

pub fn next_theme_id(id: &str) -> &'static str {
    let index = THEMES.iter().position(|theme| theme.id == id).unwrap_or(0);
    THEMES[(index + 1) % THEMES.len()].id
}
