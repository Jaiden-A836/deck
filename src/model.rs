//! Presentation document model.

pub mod element;
pub mod history;
pub mod layout;
pub mod project;
pub mod schedule;
pub mod slide;
pub mod theme;

pub use element::{Align, Crop, Element, ElementBody, MediaKind, ShapeKind, TextStyle};
pub use history::History;
pub use layout::LayoutKind;
pub use project::{Project, FORMAT_NAME, FORMAT_VERSION};
pub use schedule::Schedule;
pub use slide::{slide_label, Background, Slide};
pub use theme::Theme;
