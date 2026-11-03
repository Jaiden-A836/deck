//! Built-in slide themes plus themes loaded from JSON files.
//!
//! A deck stores `theme_id`. A non-built-in theme is also embedded on the
//! project so the file still looks right on another machine.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use crate::color::{self, Rgb};

pub const DEFAULT_ID: &str = "industrial";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub background: Rgb,
    pub title: Rgb,
    pub body: Rgb,
    pub accent: Rgb,
    pub shape: Rgb,
}

pub fn industrial() -> Theme {
    Theme {
        id: DEFAULT_ID.to_owned(),
        name: "Industrial Forge".to_owned(),
        background: color::GRAPHITE,
        title: color::WARM,
        body: color::STEEL,
        accent: color::BURNT,
        shape: color::RUST,
    }
}

fn builtin_themes() -> Vec<Theme> {
    vec![
        industrial(),
        Theme {
            id: "paper".to_owned(),
            name: "Paper".to_owned(),
            background: color::WARM,
            title: color::GRAPHITE,
            body: color::SLATE,
            accent: color::BURNT,
            shape: color::RUST,
        },
        Theme {
            id: "night".to_owned(),
            name: "Night".to_owned(),
            background: Rgb::new(0x0E, 0x11, 0x16),
            title: color::WARM,
            body: color::STEEL,
            accent: color::BURNT,
            shape: color::SLATE,
        },
        Theme {
            id: "slate".to_owned(),
            name: "Slate".to_owned(),
            background: color::SLATE,
            title: color::WARM,
            body: color::GRAPHITE,
            accent: color::BURNT,
            shape: color::RUST,
        },
    ]
}

fn catalog() -> &'static RwLock<Vec<Theme>> {
    static CATALOG: OnceLock<RwLock<Vec<Theme>>> = OnceLock::new();
    CATALOG.get_or_init(|| RwLock::new(builtin_themes()))
}

fn read<T>(body: impl FnOnce(&[Theme]) -> T) -> T {
    let guard = catalog().read().unwrap_or_else(|error| error.into_inner());
    body(&guard)
}

fn write<T>(body: impl FnOnce(&mut Vec<Theme>) -> T) -> T {
    let mut guard = catalog().write().unwrap_or_else(|error| error.into_inner());
    body(&mut guard)
}

pub fn is_builtin(id: &str) -> bool {
    builtin_themes().iter().any(|theme| theme.id == id)
}

pub fn by_id(id: &str) -> Theme {
    read(|themes| {
        themes
            .iter()
            .find(|theme| theme.id == id)
            .cloned()
            .unwrap_or_else(industrial)
    })
}

pub fn themes() -> Vec<Theme> {
    read(|themes| themes.to_vec())
}

pub fn contains(id: &str) -> bool {
    read(|themes| themes.iter().any(|theme| theme.id == id))
}

pub fn next_id(id: &str) -> String {
    read(|themes| {
        let index = themes.iter().position(|theme| theme.id == id).unwrap_or(0);
        themes[(index + 1) % themes.len()].id.clone()
    })
}

/// Store a theme that arrived inside a deck. Built-in ids are left unchanged.
pub fn install(theme: Theme) {
    if is_builtin(&theme.id) {
        return;
    }
    write(|themes| {
        if let Some(slot) = themes.iter_mut().find(|item| item.id == theme.id) {
            *slot = theme;
        } else {
            themes.push(theme);
        }
    });
}

pub fn pack_for(theme: &Theme) -> Option<Theme> {
    if is_builtin(&theme.id) {
        None
    } else {
        Some(theme.clone())
    }
}

pub fn user_theme_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("DECK_THEMES") {
        return Some(PathBuf::from(dir));
    }
    home().map(|dir| dir.join(".deck").join("themes"))
}

/// Load `*.json` theme files. Missing default directories are ignored.
pub fn load_user_themes() -> Vec<String> {
    let Some(dir) = user_theme_dir() else {
        return Vec::new();
    };
    if !dir.exists() {
        if std::env::var_os("DECK_THEMES").is_some() {
            return vec![format!("theme directory {} does not exist", dir.display())];
        }
        return Vec::new();
    }
    load_dir(&dir)
}

pub fn load_dir(dir: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut files = match std::fs::read_dir(dir) {
        Ok(files) => files,
        Err(error) => {
            return vec![format!("theme directory {}: {error}", dir.display())];
        }
    };
    let mut paths = Vec::new();
    for entry in files.by_ref() {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            paths.push(path);
        }
    }
    paths.sort();
    for path in paths {
        match load_file(&path) {
            Ok(theme) => install(theme),
            Err(error) => warnings.push(format!("{}: {error}", path.display())),
        }
    }
    warnings
}

fn load_file(path: &Path) -> Result<Theme, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let file: ThemeFile = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    file.into_theme()
}

#[derive(Deserialize)]
struct ThemeFile {
    id: String,
    name: String,
    background: String,
    title: String,
    body: String,
    accent: String,
    shape: String,
}

impl ThemeFile {
    fn into_theme(self) -> Result<Theme, String> {
        if self.id.is_empty() || is_builtin(&self.id) {
            return Err(format!("theme id '{}' is empty or built in", self.id));
        }
        Ok(Theme {
            id: self.id,
            name: self.name,
            background: color_field("background", &self.background)?,
            title: color_field("title", &self.title)?,
            body: color_field("body", &self.body)?,
            accent: color_field("accent", &self.accent)?,
            shape: color_field("shape", &self.shape)?,
        })
    }
}

fn color_field(name: &str, value: &str) -> Result<Rgb, String> {
    Rgb::parse_hex(value).ok_or_else(|| format!("{name} needs a #RRGGBB color"))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_theme_joins_the_catalog() {
        let dir = std::env::temp_dir().join(format!("deck-themes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("harbor.json");
        std::fs::write(
            &path,
            r##"{"id":"harbor-unit","name":"Harbor","background":"#102030","title":"#E5E8EE","body":"#8F9CAC","accent":"#D97839","shape":"#A94E3B"}"##,
        )
        .unwrap();
        let warnings = load_dir(&dir);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(by_id("harbor-unit").name, "Harbor");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
