//! sRGB colors stored in the `.deck` format.

use serde::{Deserialize, Serialize};

/// 8-bit sRGB color without a separate alpha channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn parse_hex(input: &str) -> Option<Self> {
        let text = input.trim().trim_start_matches('#');
        if text.len() != 6 {
            return None;
        }
        Some(Self {
            r: u8::from_str_radix(&text[0..2], 16).ok()?,
            g: u8::from_str_radix(&text[2..4], 16).ok()?,
            b: u8::from_str_radix(&text[4..6], 16).ok()?,
        })
    }
}

pub const GRAPHITE: Rgb = Rgb::new(0x17, 0x1B, 0x21);
pub const SLATE: Rgb = Rgb::new(0x34, 0x3B, 0x46);
pub const BURNT: Rgb = Rgb::new(0xD9, 0x78, 0x39);
pub const RUST: Rgb = Rgb::new(0xA9, 0x4E, 0x3B);
pub const STEEL: Rgb = Rgb::new(0x8F, 0x9C, 0xAC);
pub const WARM: Rgb = Rgb::new(0xE5, 0xE8, 0xEE);
pub const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);
pub const BLACK: Rgb = Rgb::new(0x00, 0x00, 0x00);
