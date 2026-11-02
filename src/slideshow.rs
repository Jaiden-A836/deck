//! Slideshow navigation, independent of how a slide is drawn.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slideshow {
    index: usize,
    len: usize,
}

impl Slideshow {
    pub fn start(index: usize, len: usize) -> Option<Self> {
        if len == 0 {
            return None;
        }
        Some(Self {
            index: index.min(len - 1),
            len,
        })
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn advance(&mut self) -> bool {
        if self.index + 1 < self.len {
            self.index += 1;
            true
        } else {
            false
        }
    }

    pub fn back(&mut self) -> bool {
        if self.index > 0 {
            self.index -= 1;
            true
        } else {
            false
        }
    }

    pub fn jump(&mut self, index: usize) {
        if self.len > 0 {
            self.index = index.min(self.len - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_stops_at_the_ends() {
        let mut show = Slideshow::start(0, 2).unwrap();
        assert!(!show.back());
        assert!(show.advance());
        assert_eq!(show.index(), 1);
        assert!(!show.advance());
        show.jump(0);
        assert_eq!(show.index(), 0);
        assert!(Slideshow::start(0, 0).is_none());
    }
}
