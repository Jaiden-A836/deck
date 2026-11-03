//! Command line entry. Export flags run without a terminal.

use std::path::PathBuf;

use clap::Parser;

use crate::error::{Error, Result};
use crate::io::session;
use crate::term::run;

#[derive(Debug, Parser)]
#[command(
    name = "deck",
    about = "Lightweight cross-platform TUI presentation editor"
)]
struct Cli {
    /// Open a `.deck` project or import a `.pptx` file.
    file: Option<PathBuf>,
    /// Write a PDF of every slide.
    #[arg(long)]
    export_pdf: Option<PathBuf>,
    /// Write `slide-01.png` files into this directory.
    #[arg(long)]
    export_png_dir: Option<PathBuf>,
    /// Write `slide-01.svg` files into this directory.
    #[arg(long)]
    export_svg_dir: Option<PathBuf>,
    /// Write a PowerPoint `.pptx` file.
    #[arg(long)]
    export_pptx: Option<PathBuf>,
    /// Write an iCalendar file. Slides without a stored start become all-day events.
    #[arg(long)]
    export_ics: Option<PathBuf>,
    /// Print built-in and configured import services.
    #[arg(long)]
    list_services: bool,
}

pub fn run() -> Result<()> {
    for warning in crate::model::theme::load_user_themes() {
        eprintln!("deck: {warning}");
    }
    let cli = Cli::parse();
    if cli.list_services {
        for service in crate::integrate::services() {
            println!(
                "{}  {}  {}",
                service.id,
                service.name,
                service.extensions.join(",")
            );
        }
        return Ok(());
    }
    let exporting = cli.export_pdf.is_some()
        || cli.export_png_dir.is_some()
        || cli.export_svg_dir.is_some()
        || cli.export_pptx.is_some()
        || cli.export_ics.is_some();
    if exporting && cli.file.is_none() {
        return Err(Error::Format("export needs a .deck or .pptx file".into()));
    }
    let editor = session::open(cli.file.as_deref())?;
    if let Some(path) = &cli.export_pdf {
        session::export_pdf(&editor.project, &editor.assets, path)?;
    }
    if let Some(path) = &cli.export_png_dir {
        session::export_slides(&editor.project, &editor.assets, path, false)?;
    }
    if let Some(path) = &cli.export_svg_dir {
        session::export_slides(&editor.project, &editor.assets, path, true)?;
    }
    if let Some(path) = &cli.export_pptx {
        session::export_pptx(&editor.project, &editor.assets, path)?;
    }
    if let Some(path) = &cli.export_ics {
        session::export_ics(&editor.project, path)?;
    }
    if exporting {
        return Ok(());
    }
    run::start(editor)
}
