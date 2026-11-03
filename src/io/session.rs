//! Open, save, and recover a deck without touching the terminal.

use std::path::{Path, PathBuf};

use crate::assets::AssetStore;
use crate::editor::Editor;
use crate::error::{Error, Result};
use crate::io::{autosave, native, pptx};
use crate::model::project::Project;

pub fn open(path: Option<&Path>) -> Result<Editor> {
    let Some(path) = path else {
        let recovery = autosave::untitled_path();
        if recovery.exists() {
            let (project, assets) = native::load_path(&recovery)?;
            let mut editor = Editor::from_loaded(project, assets, None);
            editor.recovered = true;
            editor.dirty = true;
            return Ok(editor);
        }
        return Ok(Editor::new());
    };
    if let Some(editor) = crate::integrate::try_import(path)? {
        return Ok(editor);
    }
    if let Some((project, assets)) = autosave::load_if_newer(path)? {
        let mut editor = Editor::from_loaded(project, assets, Some(path.to_path_buf()));
        editor.recovered = true;
        editor.dirty = true;
        return Ok(editor);
    }
    let (project, assets) = native::load_path(path)?;
    Ok(Editor::from_loaded(
        project,
        assets,
        Some(path.to_path_buf()),
    ))
}

pub fn save(editor: &mut Editor, path: &Path) -> Result<()> {
    if is_pptx(path) {
        return Err(Error::Format(
            "save a .deck project; use export for .pptx".into(),
        ));
    }
    native::save_path(path, &editor.project, &editor.assets)?;
    autosave::clear(&autosave::autosave_path(path));
    autosave::clear(&autosave::untitled_path());
    editor.path = Some(path.to_path_buf());
    editor.dirty = false;
    editor.recovered = false;
    Ok(())
}

pub fn autosave(editor: &Editor) -> Result<PathBuf> {
    let path = match &editor.path {
        Some(path) => autosave::autosave_path(path),
        None => autosave::untitled_path(),
    };
    autosave::write(&path, &editor.project, &editor.assets)?;
    Ok(path)
}

pub fn export_pdf(project: &Project, assets: &AssetStore, path: &Path) -> Result<()> {
    let bytes = crate::io::pdf::export(project, assets)?;
    write_new(path, &bytes)
}

pub fn export_pptx(project: &Project, assets: &AssetStore, path: &Path) -> Result<()> {
    let bytes = pptx::export(project, assets)?;
    write_new(path, &bytes)
}

pub fn export_ics(project: &Project, path: &Path) -> Result<()> {
    let text = crate::integrate::export_ics(project);
    write_new(path, text.as_bytes())
}

pub fn export_slides(project: &Project, assets: &AssetStore, dir: &Path, svg: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (index, slide) in project.slides.iter().enumerate() {
        let name = format!("slide-{:02}", index + 1);
        if svg {
            let text = crate::io::svg::slide_svg(project, assets, slide, 1920, 1080)?;
            std::fs::write(dir.join(format!("{name}.svg")), text)?;
        } else {
            let bytes = crate::io::raster::slide_png(project, assets, slide, 1920, 1080)?;
            std::fs::write(dir.join(format!("{name}.png")), bytes)?;
        }
    }
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

fn is_pptx(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pptx"))
}
