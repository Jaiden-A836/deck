//! PDF export embeds one rasterized slide per page.

use printpdf::{Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, RawImage, XObjectTransform};

use crate::assets::AssetStore;
use crate::error::{Error, Result};
use crate::io::raster;
use crate::model::project::Project;

const WIDTH_MM: f32 = 338.67;
const HEIGHT_MM: f32 = 190.5;

pub fn export(project: &Project, assets: &AssetStore) -> Result<Vec<u8>> {
    let mut doc = PdfDocument::new(&project.title);
    let mut pages = Vec::new();
    let mut warnings = Vec::new();
    for slide in &project.slides {
        let png = raster::slide_png(project, assets, slide, 960, 540)?;
        let image = RawImage::decode_from_bytes(&png, &mut warnings)
            .map_err(|error| Error::Export(error.to_string()))?;
        let id = doc.add_image(&image);
        let page = PdfPage::new(
            Mm(WIDTH_MM),
            Mm(HEIGHT_MM),
            vec![Op::UseXobject {
                id,
                transform: XObjectTransform {
                    dpi: Some(72.0),
                    ..Default::default()
                },
            }],
        );
        pages.push(page);
    }
    let bytes = doc.save(&PdfSaveOptions::default(), &mut warnings);
    if bytes.is_empty() || !bytes.starts_with(b"%PDF") {
        return Err(Error::Export(
            "PDF encoder returned an empty document".into(),
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::Project;

    #[test]
    fn pdf_starts_with_header() {
        let project = Project::default();
        let bytes = export(&project, &AssetStore::default()).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
    }
}
