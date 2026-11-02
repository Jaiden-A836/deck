//! Recoverable failures from file IO, decoding, and export.

/// Error returned by Deck library operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    Image(String),
    #[error("{0}")]
    Format(String),
    #[error("{0}")]
    Export(String),
    #[error("{0}")]
    Pptx(String),
}

impl From<image::ImageError> for Error {
    fn from(value: image::ImageError) -> Self {
        Self::Image(value.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
