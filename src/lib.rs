//! Deck is a terminal presentation editor. The document model, history, and
//! exporters do not depend on a live terminal.

pub mod assets;
pub mod cli;
pub mod color;
pub mod editor;
pub mod error;
pub mod geom;
pub mod integrate;
pub mod io;
pub mod model;
pub mod slideshow;
pub mod term;

pub use error::{Error, Result};
