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
pub const DEEP: Rgb = Rgb::new(0x22, 0x27, 0x2F);
pub const SLATE: Rgb = Rgb::new(0x34, 0x3B, 0x46);
pub const LINE: Rgb = Rgb::new(0x48, 0x51, 0x5D);
pub const BURNT: Rgb = Rgb::new(0xD9, 0x78, 0x39);
pub const RUST: Rgb = Rgb::new(0xA9, 0x4E, 0x3B);
pub const STEEL: Rgb = Rgb::new(0x8F, 0x9C, 0xAC);
pub const MUTED: Rgb = Rgb::new(0xA5, 0xAD, 0xB9);
pub const WARM: Rgb = Rgb::new(0xE5, 0xE8, 0xEE);
pub const OK: Rgb = Rgb::new(0x79, 0xB8, 0x9B);
pub const WARN: Rgb = Rgb::new(0xD5, 0xA1, 0x5F);
pub const ERR: Rgb = Rgb::new(0xD1, 0x7B, 0x70);
pub const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);
pub const BLACK: Rgb = Rgb::new(0x00, 0x00, 0x00);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn industrial_forge_hex() {
        assert_eq!(GRAPHITE.to_hex(), "#171B21");
        assert_eq!(DEEP.to_hex(), "#22272F");
        assert_eq!(SLATE.to_hex(), "#343B46");
        assert_eq!(LINE.to_hex(), "#48515D");
        assert_eq!(BURNT.to_hex(), "#D97839");
        assert_eq!(RUST.to_hex(), "#A94E3B");
        assert_eq!(STEEL.to_hex(), "#8F9CAC");
        assert_eq!(MUTED.to_hex(), "#A5ADB9");
        assert_eq!(WARM.to_hex(), "#E5E8EE");
        assert_eq!(OK.to_hex(), "#79B89B");
        assert_eq!(WARN.to_hex(), "#D5A15F");
        assert_eq!(ERR.to_hex(), "#D17B70");
    }
}
