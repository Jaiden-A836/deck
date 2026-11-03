//! Terminal capability detection. Rendering falls back when a feature is absent.

use std::env;

use ratatui_image::picker::ProtocolType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDepth {
    Ansi16,
    Ansi256,
    TrueColor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caps {
    pub color: ColorDepth,
    pub graphics: String,
    pub mouse: bool,
    pub plain: bool,
    pub summary: String,
}

impl Caps {
    pub fn detect(graphics: ProtocolType, mouse: bool) -> Self {
        let plain = env::var("NO_COLOR").is_ok_and(|value| !value.is_empty())
            || env::var("TERM").is_ok_and(|term| term == "dumb");
        let color = if plain {
            ColorDepth::Ansi16
        } else if env_is("COLORTERM", &["truecolor", "24bit"]) {
            ColorDepth::TrueColor
        } else if env::var("TERM").is_ok_and(|term| term.contains("256color")) {
            ColorDepth::Ansi256
        } else {
            ColorDepth::Ansi16
        };
        let graphics = match graphics {
            ProtocolType::Kitty => "kitty",
            ProtocolType::Iterm2 => "iterm2",
            ProtocolType::Sixel => "sixel",
            ProtocolType::Halfblocks => "halfblocks",
        };
        let color_label = if plain {
            "plain"
        } else {
            match color {
                ColorDepth::TrueColor => "truecolor",
                ColorDepth::Ansi256 => "256-color",
                ColorDepth::Ansi16 => "16-color",
            }
        };
        let mouse_label = if mouse { "mouse" } else { "no mouse" };
        Self {
            color,
            graphics: graphics.to_owned(),
            mouse,
            plain,
            summary: format!("{color_label}, {graphics}, {mouse_label}"),
        }
    }
}

fn env_is(key: &str, values: &[&str]) -> bool {
    env::var(key).is_ok_and(|value| {
        values
            .iter()
            .any(|expected| value.eq_ignore_ascii_case(expected))
    })
}
