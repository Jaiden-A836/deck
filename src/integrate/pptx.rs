//! PowerPoint import as one service beside the calendar and outline importers.

use std::path::Path;

use crate::editor::Editor;
use crate::error::Result;
use crate::integrate::{Service, ServiceInfo};
use crate::io::pptx;

pub struct PptxService;

impl Service for PptxService {
    fn info(&self) -> ServiceInfo {
        ServiceInfo {
            id: "pptx".to_owned(),
            name: "PowerPoint".to_owned(),
            extensions: vec!["pptx".to_owned()],
        }
    }

    fn import(&self, path: &Path) -> Result<Editor> {
        let bytes = std::fs::read(path)?;
        let (project, assets) = pptx::import(&bytes)?;
        Ok(Editor::from_loaded(project, assets, None))
    }
}
