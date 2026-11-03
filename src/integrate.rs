//! Importers that turn another file into a deck. The terminal does not call these directly.

mod cards;
mod external;
mod ics;
mod outline;
mod pptx;

use std::path::Path;
use std::sync::OnceLock;

use crate::editor::Editor;
use crate::error::Result;

pub use ics::export_ics;

pub struct ServiceInfo {
    pub id: String,
    pub name: String,
    pub extensions: Vec<String>,
}

trait Service: Send + Sync {
    fn info(&self) -> ServiceInfo;
    fn import(&self, path: &Path) -> Result<Editor>;
}

struct Registry {
    services: Vec<Box<dyn Service>>,
}

impl Registry {
    fn builtin() -> Self {
        let mut services: Vec<Box<dyn Service>> = vec![
            Box::new(pptx::PptxService),
            Box::new(ics::IcsService),
            Box::new(outline::OutlineService),
        ];
        for service in external::load() {
            services.push(Box::new(service));
        }
        Self { services }
    }

    fn find(&self, extension: &str) -> Option<&dyn Service> {
        self.services.iter().find_map(|service| {
            let info = service.info();
            info.extensions
                .iter()
                .any(|ext| ext.eq_ignore_ascii_case(extension))
                .then_some(service.as_ref())
        })
    }
}

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(Registry::builtin)
}

pub fn services() -> Vec<ServiceInfo> {
    registry()
        .services
        .iter()
        .map(|service| service.info())
        .collect()
}

/// Import a non-`.deck` file when a service owns its extension.
pub fn try_import(path: &Path) -> Result<Option<Editor>> {
    let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
        return Ok(None);
    };
    if extension.eq_ignore_ascii_case("deck") {
        return Ok(None);
    }
    let Some(service) = registry().find(extension) else {
        return Ok(None);
    };
    let mut editor = service.import(path)?;
    editor.dirty = true;
    editor.path = None;
    Ok(Some(editor))
}
