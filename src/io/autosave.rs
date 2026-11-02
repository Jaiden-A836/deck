//! Autosave files sit beside a saved deck, or in the temp directory when untitled.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::assets::AssetStore;
use crate::error::Result;
use crate::io::native;
use crate::model::project::Project;

pub fn autosave_path(project_path: &Path) -> PathBuf {
    let name = project_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("deck");
    project_path.with_file_name(format!("{name}.autosave"))
}

pub fn untitled_path() -> PathBuf {
    std::env::temp_dir().join("deck-recovery.deck")
}

pub fn write(path: &Path, project: &Project, assets: &AssetStore) -> Result<()> {
    native::save_path(path, project, assets)
}

pub fn load_if_newer(project_path: &Path) -> Result<Option<(Project, AssetStore)>> {
    let autosave = autosave_path(project_path);
    if !autosave.exists() {
        return Ok(None);
    }
    let auto_time = modified(&autosave)?;
    let project_time = if project_path.exists() {
        Some(modified(project_path)?)
    } else {
        None
    };
    if project_time.is_some_and(|time| time >= auto_time) {
        return Ok(None);
    }
    native::load_path(&autosave).map(Some)
}

pub fn clear(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn modified(path: &Path) -> Result<SystemTime> {
    Ok(std::fs::metadata(path)?.modified()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::Project;

    #[test]
    fn newer_autosave_is_recovered() {
        let dir = std::env::temp_dir().join(format!("deck-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("talk.deck");
        let project = Project::default();
        let assets = AssetStore::default();
        native::save_path(&path, &project, &assets).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut edited = project.clone();
        edited.title = "Recovered".into();
        write(&autosave_path(&path), &edited, &assets).unwrap();
        let (loaded, _) = load_if_newer(&path).unwrap().unwrap();
        assert_eq!(loaded.title, "Recovered");
        clear(&autosave_path(&path));
        assert!(load_if_newer(&path).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
