//! Normalized slide geometry. Coordinates are fractions of the slide, so the
//! same document maps to the terminal, PNG, SVG, PDF, and PowerPoint.

use serde::{Deserialize, Serialize};

/// Rectangle in slide space. `x` and `y` are the top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NormRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for NormRect {
    fn default() -> Self {
        Self::new(0.2, 0.2, 0.4, 0.2)
    }
}

impl NormRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn clamp_min(self) -> Self {
        let w = self.w.max(MIN_SIZE);
        let h = self.h.max(MIN_SIZE);
        let x = self.x.clamp(0.0, 1.0 - w);
        let y = self.y.clamp(0.0, 1.0 - h);
        Self { x, y, w, h }
    }
}

pub const MIN_SIZE: f32 = 0.04;

/// Which part of an element a pointer is acting on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Move,
    N,
    S,
    E,
    W,
    Ne,
    Nw,
    Se,
    Sw,
}

/// Apply a pointer delta, in normalized slide units, to a starting rectangle.
pub fn apply_handle(origin: NormRect, handle: Handle, dx: f32, dy: f32) -> NormRect {
    let mut r = origin;
    match handle {
        Handle::Move => {
            r.x += dx;
            r.y += dy;
        }
        Handle::N => {
            r.y += dy;
            r.h -= dy;
        }
        Handle::S => r.h += dy,
        Handle::W => {
            r.x += dx;
            r.w -= dx;
        }
        Handle::E => r.w += dx,
        Handle::Ne => {
            r.y += dy;
            r.h -= dy;
            r.w += dx;
        }
        Handle::Nw => {
            r.x += dx;
            r.w -= dx;
            r.y += dy;
            r.h -= dy;
        }
        Handle::Se => {
            r.w += dx;
            r.h += dy;
        }
        Handle::Sw => {
            r.x += dx;
            r.w -= dx;
            r.h += dy;
        }
    }
    r.clamp_min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_and_resize_keep_a_minimum_size() {
        let origin = NormRect::new(0.2, 0.2, 0.3, 0.3);
        let moved = apply_handle(origin, Handle::Move, 0.1, -0.05);
        assert!((moved.x - 0.3).abs() < 1e-5);
        assert!((moved.y - 0.15).abs() < 1e-5);

        let shrunk = apply_handle(origin, Handle::E, -1.0, 0.0);
        assert!(shrunk.w >= MIN_SIZE - 1e-5);
    }
}
