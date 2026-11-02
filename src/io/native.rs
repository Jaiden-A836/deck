//! Versioned `.deck` packages: a zip with `manifest.json` and an `assets/` tree.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::assets::{Asset, AssetMeta, AssetStore};
use crate::error::{Error, Result};
use crate::model::project::{Project, FORMAT_NAME, FORMAT_VERSION};

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    project: Project,
    assets: Vec<AssetMeta>,
}

pub fn save_bytes(project: &Project, assets: &AssetStore) -> Result<Vec<u8>> {
    if project.slides.is_empty() {
        return Err(Error::Format("a deck needs at least one slide".into()));
    }
    let manifest = Manifest {
        format: FORMAT_NAME.to_owned(),
        version: FORMAT_VERSION,
        project: project.clone(),
        assets: assets.metas(),
    };
    let json = serde_json::to_vec_pretty(&manifest)?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file("manifest.json", options)?;
    writer.write_all(&json)?;
    for asset in assets.iter() {
        let name = asset.meta.file.as_str();
        if !is_safe_asset_path(name) {
            return Err(Error::Format(format!("unsafe asset path {name}")));
        }
        writer.start_file(name, options)?;
        writer.write_all(&asset.bytes)?;
    }
    let cursor = writer.finish()?;
    Ok(cursor.into_inner())
}

pub fn load_bytes(bytes: &[u8]) -> Result<(Project, AssetStore)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| Error::Format(format!("not a .deck package ({error})")))?;
    let mut manifest_text = String::new();
    {
        let mut file = archive
            .by_name("manifest.json")
            .map_err(|_| Error::Format("manifest.json is missing".into()))?;
        file.read_to_string(&mut manifest_text)?;
    }
    let manifest: Manifest = serde_json::from_str(&manifest_text)
        .map_err(|error| Error::Format(format!("invalid manifest: {error}")))?;
    if manifest.format != FORMAT_NAME {
        return Err(Error::Format(format!(
            "unknown package format {}",
            manifest.format
        )));
    }
    if manifest.version == 0 || manifest.version > FORMAT_VERSION {
        return Err(Error::Format(format!(
            "unsupported .deck version {}",
            manifest.version
        )));
    }
    let mut store = AssetStore::default();
    for meta in manifest.assets {
        if !is_safe_asset_path(&meta.file) {
            return Err(Error::Format(format!("unsafe asset path {}", meta.file)));
        }
        let mut file = archive
            .by_name(&meta.file)
            .map_err(|_| Error::Format(format!("missing asset {}", meta.file)))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        store.insert(Asset {
            meta,
            bytes: std::sync::Arc::new(bytes),
        });
    }
    let mut project = manifest.project;
    project.normalize();
    Ok((project, store))
}

pub fn save_path(path: &Path, project: &Project, assets: &AssetStore) -> Result<()> {
    let bytes = save_bytes(project, assets)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let temp = path.with_extension("deck.partial");
    std::fs::write(&temp, &bytes)?;
    if std::fs::rename(&temp, path).is_err() {
        std::fs::write(path, &bytes)?;
        let _ = std::fs::remove_file(&temp);
    }
    Ok(())
}

pub fn load_path(path: &Path) -> Result<(Project, AssetStore)> {
    let bytes = std::fs::read(path)?;
    load_bytes(&bytes)
}

fn is_safe_asset_path(path: &str) -> bool {
    !path.contains("..")
        && !path.contains('\\')
        && !path.starts_with('/')
        && path.starts_with("assets/")
        && path.matches('/').count() == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{Asset, AssetMeta, ImageFormat};
    use crate::model::project::Project;
    use std::sync::Arc;

    #[test]
    fn round_trip_preserves_text_and_images() {
        let project = Project {
            title: "Demo".into(),
            ..Project::default()
        };
        let mut store = AssetStore::default();
        store.insert(Asset {
            meta: AssetMeta {
                id: 9,
                name: "a.png".into(),
                format: ImageFormat::Png,
                file: "assets/9.png".into(),
            },
            bytes: Arc::new(b"\x89PNG".to_vec()),
        });
        let bytes = save_bytes(&project, &store).unwrap();
        let (loaded, assets) = load_bytes(&bytes).unwrap();
        assert_eq!(loaded.title, "Demo");
        assert_eq!(loaded.slides.len(), project.slides.len());
        assert_eq!(assets.get(9).unwrap().bytes.as_slice(), b"\x89PNG");
    }

    #[test]
    fn invalid_packages_fail() {
        assert!(load_bytes(b"hello").is_err());
        let mut project = Project::default();
        let bytes = save_bytes(&project, &AssetStore::default()).unwrap();
        let (mut loaded, _) = load_bytes(&bytes).unwrap();
        loaded.title.clear();
        project.slides.clear();
        assert!(save_bytes(&project, &AssetStore::default()).is_err());

        let bad = br#"{"format":"deck","version":99,"project":{"title":"x","theme_id":"industrial","next_id":1,"slides":[]},"assets":[]}"#;
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("manifest.json", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bad).unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let error = load_bytes(&bytes).unwrap_err();
        assert!(error.to_string().contains("version"));
    }
}
