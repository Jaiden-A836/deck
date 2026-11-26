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

pub const GRAPHITE: Rgb = Rgb::new(
    forge_ui::rgb::GRAPHITE.0,
    forge_ui::rgb::GRAPHITE.1,
    forge_ui::rgb::GRAPHITE.2,
);
pub const DEEP: Rgb = Rgb::new(
    forge_ui::rgb::SURFACE.0,
    forge_ui::rgb::SURFACE.1,
    forge_ui::rgb::SURFACE.2,
);
pub const SLATE: Rgb = Rgb::new(
    forge_ui::rgb::SLATE.0,
    forge_ui::rgb::SLATE.1,
    forge_ui::rgb::SLATE.2,
);
pub const LINE: Rgb = Rgb::new(
    forge_ui::rgb::BORDER.0,
    forge_ui::rgb::BORDER.1,
    forge_ui::rgb::BORDER.2,
);
pub const BURNT: Rgb = Rgb::new(
    forge_ui::rgb::BURNT_ORANGE.0,
    forge_ui::rgb::BURNT_ORANGE.1,
    forge_ui::rgb::BURNT_ORANGE.2,
);
pub const RUST: Rgb = Rgb::new(
    forge_ui::rgb::RUST_RED.0,
    forge_ui::rgb::RUST_RED.1,
    forge_ui::rgb::RUST_RED.2,
);
pub const STEEL: Rgb = Rgb::new(
    forge_ui::rgb::STEEL.0,
    forge_ui::rgb::STEEL.1,
    forge_ui::rgb::STEEL.2,
);
pub const MUTED: Rgb = Rgb::new(
    forge_ui::rgb::MUTED.0,
    forge_ui::rgb::MUTED.1,
    forge_ui::rgb::MUTED.2,
);
pub const WARM: Rgb = Rgb::new(
    forge_ui::rgb::WARM_LIGHT.0,
    forge_ui::rgb::WARM_LIGHT.1,
    forge_ui::rgb::WARM_LIGHT.2,
);
pub const OK: Rgb = Rgb::new(
    forge_ui::rgb::OK.0,
    forge_ui::rgb::OK.1,
    forge_ui::rgb::OK.2,
);
pub const WARN: Rgb = Rgb::new(
    forge_ui::rgb::WARN.0,
    forge_ui::rgb::WARN.1,
    forge_ui::rgb::WARN.2,
);
pub const ERR: Rgb = Rgb::new(
    forge_ui::rgb::ERR.0,
    forge_ui::rgb::ERR.1,
    forge_ui::rgb::ERR.2,
);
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
