//! Editing operations. This type owns the document and undo stack.

use std::path::PathBuf;

use crate::assets::{Asset, AssetStore};
use crate::color::Rgb;
use crate::geom::{apply_handle, Handle, NormRect};
use crate::model::element::{Align, Crop, Element, ElementBody, MediaKind, ShapeKind, TextStyle};
use crate::model::layout::{self, LayoutKind};
use crate::model::project::Project;
use crate::model::slide::{slide_label, Background, Slide};
use crate::model::theme::{self, Theme};
use crate::model::History;

#[derive(Debug)]
pub struct Editor {
    pub project: Project,
    pub assets: AssetStore,
    pub history: History,
    pub slide_index: usize,
    pub selected: Option<u64>,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub recovered: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    pub fn new() -> Self {
        Self {
            project: Project::default(),
            assets: AssetStore::default(),
            history: History::default(),
            slide_index: 0,
            selected: None,
            path: None,
            dirty: false,
            recovered: false,
        }
    }

    pub fn from_loaded(project: Project, assets: AssetStore, path: Option<PathBuf>) -> Self {
        let mut project = project;
        project.normalize();
        Self {
            project,
            assets,
            history: History::default(),
            slide_index: 0,
            selected: None,
            path,
            dirty: false,
            recovered: false,
        }
    }

    pub fn slide_count(&self) -> usize {
        self.project.slides.len()
    }

    pub fn current(&self) -> &Slide {
        &self.project.slides[self.slide_index]
    }

    pub fn label(&self, index: usize) -> String {
        slide_label(&self.project.slides[index], index + 1)
    }

    pub fn theme(&self) -> Theme {
        self.project.theme()
    }

    fn snapshot(&mut self) {
        self.history.push(&self.project);
        self.dirty = true;
    }

    fn slide_mut(&mut self) -> &mut Slide {
        let index = self.slide_index;
        &mut self.project.slides[index]
    }

    fn clamp_selection(&mut self) {
        if self.slide_index >= self.project.slides.len() {
            self.slide_index = self.project.slides.len().saturating_sub(1);
        }
        if let Some(id) = self.selected {
            if self.current().element(id).is_none() {
                self.selected = None;
            }
        }
    }

    pub fn select_slide(&mut self, index: usize) {
        if index < self.project.slides.len() {
            self.slide_index = index;
            self.selected = None;
        }
    }

    pub fn add_slide(&mut self) {
        self.snapshot();
        let id = self.project.alloc_id();
        let mut slide = Slide {
            id,
            layout: LayoutKind::TitleBody,
            background: Background::Theme,
            elements: Vec::new(),
            event: None,
        };
        let theme = self.project.theme();
        layout::apply(&mut slide, &theme, &mut self.project.next_id);
        self.slide_index += 1;
        self.project.slides.insert(self.slide_index, slide);
        self.selected = None;
    }

    pub fn duplicate_slide(&mut self) {
        self.snapshot();
        let mut copy = self.current().clone();
        copy.id = self.project.alloc_id();
        for element in &mut copy.elements {
            element.id = self.project.alloc_id();
        }
        self.slide_index += 1;
        self.project.slides.insert(self.slide_index, copy);
        self.selected = None;
    }

    pub fn delete_slide(&mut self) -> bool {
        if self.project.slides.len() <= 1 {
            return false;
        }
        self.snapshot();
        self.project.slides.remove(self.slide_index);
        if self.slide_index >= self.project.slides.len() {
            self.slide_index = self.project.slides.len() - 1;
        }
        self.selected = None;
        true
    }

    pub fn reorder_slide(&mut self, to: usize) {
        if to >= self.project.slides.len() || to == self.slide_index {
            return;
        }
        self.snapshot();
        let slide = self.project.slides.remove(self.slide_index);
        self.project.slides.insert(to, slide);
        self.slide_index = to;
    }

    pub fn apply_layout(&mut self, layout: LayoutKind) {
        self.snapshot();
        let theme = self.project.theme();
        let index = self.slide_index;
        self.project.slides[index].layout = layout;
        let mut next_id = self.project.next_id;
        layout::apply(&mut self.project.slides[index], &theme, &mut next_id);
        self.project.next_id = next_id;
        self.selected = None;
    }

    pub fn cycle_layout(&mut self) {
        let next = self.current().layout.next();
        self.apply_layout(next);
    }

    pub fn set_theme(&mut self, theme_id: &str) {
        let next = theme::by_id(theme_id);
        if next.id == self.project.theme_id {
            return;
        }
        self.snapshot();
        let old = self.project.theme();
        recolor(&mut self.project, &old, &next);
        self.project.theme_pack = theme::pack_for(&next);
        self.project.theme_id = next.id;
    }

    pub fn cycle_theme(&mut self) {
        let next = theme::next_id(&self.project.theme_id);
        self.set_theme(&next);
    }

    pub fn cycle_background(&mut self) {
        self.snapshot();
        let theme = self.project.theme();
        let background = &mut self.slide_mut().background;
        *background = match *background {
            Background::Theme => Background::Solid {
                color: theme.background,
            },
            Background::Solid { color } if color == theme.background => Background::Solid {
                color: theme.accent,
            },
            Background::Solid { color } if color == theme.accent => {
                Background::Solid { color: theme.title }
            }
            Background::Solid { .. } => Background::Theme,
        };
    }

    pub fn add_text(&mut self) -> u64 {
        self.snapshot();
        let theme = self.project.theme();
        let id = self.project.alloc_id();
        self.slide_mut().elements.push(Element {
            id,
            frame: NormRect::new(0.2, 0.35, 0.5, 0.16),
            body: ElementBody::Text {
                content: "Text".to_owned(),
                style: TextStyle {
                    size: 32.0,
                    bold: false,
                    italic: false,
                    align: Align::Left,
                    color: theme.title,
                },
            },
        });
        self.selected = Some(id);
        id
    }

    pub fn add_shape(&mut self, kind: ShapeKind) -> u64 {
        self.snapshot();
        let fill = self.project.theme().accent;
        let id = self.project.alloc_id();
        self.slide_mut().elements.push(Element {
            id,
            frame: NormRect::new(0.28, 0.28, 0.28, 0.28),
            body: ElementBody::Shape {
                kind,
                fill,
                stroke: None,
            },
        });
        self.selected = Some(id);
        id
    }

    pub fn add_image(&mut self, mut asset: Asset) -> u64 {
        self.snapshot();
        let id = if asset.meta.id == 0 {
            self.project.alloc_id()
        } else {
            asset.meta.id
        };
        if self.project.next_id <= id {
            self.project.next_id = id + 1;
        }
        asset.meta.id = id;
        asset.meta.file = format!("assets/{id}.{}", asset.meta.format.extension());
        self.assets.insert(asset);
        let element_id = self.project.alloc_id();
        self.slide_mut().elements.push(Element {
            id: element_id,
            frame: NormRect::new(0.18, 0.16, 0.5, 0.5),
            body: ElementBody::Image {
                asset_id: id,
                crop: Crop::default(),
            },
        });
        self.selected = Some(element_id);
        element_id
    }

    pub fn add_media(&mut self, source: &std::path::Path) -> u64 {
        self.snapshot();
        let kind = MediaKind::from_path(source);
        let label = source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("media")
            .to_owned();
        let id = self.project.alloc_id();
        self.slide_mut().elements.push(Element {
            id,
            frame: NormRect::new(0.18, 0.2, 0.64, 0.22),
            body: ElementBody::Media {
                kind,
                label,
                source: source.display().to_string(),
            },
        });
        self.selected = Some(id);
        id
    }

    pub fn select_at(&mut self, x: f32, y: f32) -> Option<u64> {
        let id = self.current().hit_test(x, y);
        self.selected = id;
        id
    }

    pub fn select_element(&mut self, id: Option<u64>) {
        self.selected = id.filter(|id| self.current().element(*id).is_some());
    }

    pub fn cycle_selection(&mut self) {
        let ids: Vec<u64> = self
            .current()
            .elements
            .iter()
            .map(|element| element.id)
            .collect();
        if ids.is_empty() {
            self.selected = None;
            return;
        }
        let next = match self.selected {
            Some(current) => ids
                .iter()
                .position(|id| *id == current)
                .map(|index| (index + 1) % ids.len())
                .unwrap_or(0),
            None => 0,
        };
        self.selected = Some(ids[next]);
    }

    pub fn delete_selected(&mut self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        self.snapshot();
        self.slide_mut().elements.retain(|element| element.id != id);
        self.selected = None;
        true
    }

    pub fn duplicate_selected(&mut self) -> Option<u64> {
        let id = self.selected?;
        let mut copy = self.current().element(id)?.clone();
        self.snapshot();
        copy.id = self.project.alloc_id();
        copy.frame.x = (copy.frame.x + 0.03).min(1.0 - copy.frame.w);
        copy.frame.y = (copy.frame.y + 0.03).min(1.0 - copy.frame.h);
        let new_id = copy.id;
        self.slide_mut().elements.push(copy);
        self.selected = Some(new_id);
        Some(new_id)
    }

    pub fn begin_gesture(&mut self) {
        self.snapshot();
    }

    pub fn image_crop(&self, id: u64) -> Option<Crop> {
        let element = self.current().element(id)?;
        match &element.body {
            ElementBody::Image { crop, .. } => Some(*crop),
            _ => None,
        }
    }

    pub fn set_crop(&mut self, id: u64, crop: Crop) {
        if let Some(element) = self.slide_mut().element_mut(id) {
            if let ElementBody::Image { crop: slot, .. } = &mut element.body {
                *slot = crop.sanitized();
                self.dirty = true;
            }
        }
    }

    pub fn set_frame(&mut self, id: u64, frame: NormRect) {
        if let Some(element) = self.slide_mut().element_mut(id) {
            element.frame = frame.clamp_min();
            self.dirty = true;
        }
    }

    pub fn nudge(&mut self, handle: Handle, dx: f32, dy: f32) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(origin) = self.current().element(id).map(|element| element.frame) else {
            return;
        };
        self.snapshot();
        self.set_frame(id, apply_handle(origin, handle, dx, dy));
    }

    pub fn set_text(&mut self, id: u64, content: String) {
        if let Some(element) = self.slide_mut().element_mut(id) {
            if let ElementBody::Text { content: slot, .. } = &mut element.body {
                *slot = content;
                self.dirty = true;
            }
        }
    }

    pub fn selected_text_mut(&mut self) -> Option<&mut String> {
        let id = self.selected?;
        match &mut self.slide_mut().element_mut(id)?.body {
            ElementBody::Text { content, .. } => Some(content),
            _ => None,
        }
    }

    pub fn with_text_style(&mut self, f: impl FnOnce(&mut TextStyle)) {
        let Some(id) = self.selected else {
            return;
        };
        if !matches!(
            self.current().element(id).map(|element| &element.body),
            Some(ElementBody::Text { .. })
        ) {
            return;
        }
        self.snapshot();
        if let Some(ElementBody::Text { style, .. }) = self
            .slide_mut()
            .element_mut(id)
            .map(|element| &mut element.body)
        {
            f(style);
        }
    }

    pub fn adjust_font(&mut self, delta: f32) {
        self.with_text_style(|style| {
            style.size = (style.size + delta).clamp(12.0, 120.0);
        });
    }

    pub fn toggle_bold(&mut self) {
        self.with_text_style(|style| style.bold = !style.bold);
    }

    pub fn toggle_italic(&mut self) {
        self.with_text_style(|style| style.italic = !style.italic);
    }

    pub fn cycle_align(&mut self) {
        self.with_text_style(|style| style.align = style.align.next());
    }

    pub fn cycle_text_color(&mut self) {
        let palette = color_cycle(&self.theme());
        self.with_text_style(|style| {
            style.color = cycle_rgb(style.color, &palette);
        });
    }

    pub fn cycle_fill(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        if !matches!(
            self.current().element(id).map(|el| &el.body),
            Some(ElementBody::Shape { .. })
        ) {
            return;
        }
        let palette = color_cycle(&self.theme());
        self.snapshot();
        if let Some(ElementBody::Shape { fill, .. }) =
            self.slide_mut().element_mut(id).map(|el| &mut el.body)
        {
            *fill = cycle_rgb(*fill, &palette);
        }
    }

    pub fn cycle_shape_kind(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        if !matches!(
            self.current().element(id).map(|el| &el.body),
            Some(ElementBody::Shape { .. })
        ) {
            return;
        }
        self.snapshot();
        if let Some(ElementBody::Shape { kind, .. }) =
            self.slide_mut().element_mut(id).map(|el| &mut el.body)
        {
            *kind = kind.next();
        }
    }

    pub fn nudge_crop(&mut self, delta: f32) {
        let Some(id) = self.selected else {
            return;
        };
        if !matches!(
            self.current().element(id).map(|el| &el.body),
            Some(ElementBody::Image { .. })
        ) {
            return;
        }
        self.snapshot();
        if let Some(ElementBody::Image { crop, .. }) =
            self.slide_mut().element_mut(id).map(|el| &mut el.body)
        {
            crop.left = (crop.left + delta).max(0.0);
            crop.top = (crop.top + delta).max(0.0);
            crop.right = (crop.right + delta).max(0.0);
            crop.bottom = (crop.bottom + delta).max(0.0);
            *crop = crop.sanitized();
        }
    }

    pub fn reset_crop(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        self.snapshot();
        if let Some(ElementBody::Image { crop, .. }) =
            self.slide_mut().element_mut(id).map(|el| &mut el.body)
        {
            *crop = Crop::default();
        }
    }

    pub fn bring_forward(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(index) = self
            .current()
            .elements
            .iter()
            .position(|element| element.id == id)
        else {
            return;
        };
        if index + 1 >= self.current().elements.len() {
            return;
        }
        self.snapshot();
        self.slide_mut().elements.swap(index, index + 1);
    }

    pub fn send_backward(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(index) = self
            .current()
            .elements
            .iter()
            .position(|element| element.id == id)
        else {
            return;
        };
        if index == 0 {
            return;
        }
        self.snapshot();
        self.slide_mut().elements.swap(index, index - 1);
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.undo(self.project.clone()) else {
            return false;
        };
        self.project = previous;
        self.sync_ids();
        self.clamp_selection();
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.redo(self.project.clone()) else {
            return false;
        };
        self.project = next;
        self.sync_ids();
        self.clamp_selection();
        self.dirty = true;
        true
    }

    fn sync_ids(&mut self) {
        let mut max = 0u64;
        for asset in self.assets.iter() {
            max = max.max(asset.meta.id);
        }
        for slide in &self.project.slides {
            max = max.max(slide.id);
            for element in &slide.elements {
                max = max.max(element.id);
            }
        }
        if self.project.next_id <= max {
            self.project.next_id = max + 1;
        }
    }
}

fn color_cycle(theme: &Theme) -> [Rgb; 6] {
    [
        theme.title,
        theme.body,
        theme.accent,
        theme.shape,
        crate::color::WHITE,
        crate::color::BLACK,
    ]
}

fn cycle_rgb(current: Rgb, palette: &[Rgb]) -> Rgb {
    let index = palette
        .iter()
        .position(|color| *color == current)
        .unwrap_or(0);
    palette[(index + 1) % palette.len()]
}

fn recolor(project: &mut Project, old: &Theme, new: &Theme) {
    for slide in &mut project.slides {
        for element in &mut slide.elements {
            match &mut element.body {
                ElementBody::Text { style, .. } => {
                    style.color = map_color(style.color, old, new);
                }
                ElementBody::Shape { fill, stroke, .. } => {
                    *fill = map_color(*fill, old, new);
                    if let Some(color) = stroke {
                        *color = map_color(*color, old, new);
                    }
                }
                ElementBody::Image { .. } | ElementBody::Media { .. } => {}
            }
        }
    }
}

fn map_color(color: Rgb, old: &Theme, new: &Theme) -> Rgb {
    if color == old.title {
        new.title
    } else if color == old.body {
        new.body
    } else if color == old.accent {
        new.accent
    } else if color == old.shape {
        new.shape
    } else if color == old.background {
        new.background
    } else {
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{Asset, AssetMeta, ImageFormat};
    use std::sync::Arc;

    #[test]
    fn slides_undo_and_selection() {
        let mut editor = Editor::new();
        assert_eq!(editor.slide_count(), 1);
        editor.add_slide();
        editor.duplicate_slide();
        assert_eq!(editor.slide_count(), 3);
        editor.reorder_slide(0);
        assert_eq!(editor.slide_index, 0);
        assert!(editor.undo());
        assert_eq!(editor.slide_count(), 3);
        editor.delete_slide();
        assert!(editor.delete_slide());
        assert!(!editor.delete_slide());
        assert_eq!(editor.slide_count(), 1);

        let id = editor.add_text();
        editor.begin_gesture();
        editor.set_text(id, "Hello".into());
        assert_eq!(
            editor.current().element(id).unwrap().text_content(),
            Some("Hello")
        );
        assert!(editor.undo());
        assert_eq!(
            editor.current().element(id).unwrap().text_content(),
            Some("Text")
        );
        editor.delete_selected();
        assert!(editor.current().element(id).is_none());
        assert!(editor.undo());
        assert!(editor.current().element(id).is_some());
    }

    #[test]
    fn theme_recolors_matching_text_and_image_round_trip_id() {
        let mut editor = Editor::new();
        let before = editor.current().elements[0].clone();
        editor.set_theme("paper");
        let after = &editor.current().elements[0];
        if let (ElementBody::Text { style: old, .. }, ElementBody::Text { style: new, .. }) =
            (&before.body, &after.body)
        {
            assert_ne!(old.color, new.color);
        } else {
            panic!("expected text");
        }
        assert!(editor.undo());
        assert_eq!(editor.project.theme_id, "industrial");

        let asset = Asset {
            meta: AssetMeta {
                id: 50,
                name: "dot.png".into(),
                format: ImageFormat::Png,
                file: "assets/50.png".into(),
            },
            bytes: Arc::new(vec![1, 2, 3]),
        };
        let id = editor.add_image(asset);
        assert!(matches!(
            editor.current().element(id).unwrap().body,
            ElementBody::Image { asset_id: 50, .. }
        ));
        editor.nudge_crop(0.1);
        match &editor.current().element(id).unwrap().body {
            ElementBody::Image { crop, .. } => assert!(crop.left > 0.0),
            _ => panic!("image"),
        }
        editor.reset_crop();
        editor.undo();
    }
}
