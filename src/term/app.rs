//! Editor session state that the TUI needs in addition to the document.

use std::collections::HashMap;
use std::time::Instant;

use ratatui::layout::Rect;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;

use crate::editor::Editor;
use crate::geom::{Handle, NormRect};
use crate::term::caps::Caps;
use crate::term::view;

#[derive(Clone, Debug)]
pub enum PromptKind {
    Open,
    Save,
    Image,
    Media,
    Export,
}

#[derive(Clone, Debug)]
pub enum Mode {
    Normal,
    Text { id: u64, cursor: usize },
    Prompt { kind: PromptKind, buffer: String },
    Present { index: usize },
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Text,
    Shape,
    Image,
    Layout,
    Theme,
    Undo,
    Redo,
    Present,
    Save,
    Open,
    Export,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropAction {
    FontDown,
    FontUp,
    Bold,
    Italic,
    Align,
    TextColor,
    Fill,
    Shape,
    CropIn,
    CropOut,
    CropReset,
    Layout,
    Background,
    Theme,
    Forward,
    Back,
}

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub id: u64,
    pub handle: Handle,
    pub origin: NormRect,
    pub crop: Option<crate::model::element::Crop>,
    pub start_nx: f32,
    pub start_ny: f32,
    pub changed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Zones {
    pub tools: Vec<(Rect, Tool)>,
    pub props: Vec<(Rect, PropAction)>,
    pub thumbs: Rect,
    pub thumb_stride: u16,
    pub thumb_start: usize,
    pub canvas: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageKey {
    pub asset: u64,
    pub crop: (u16, u16, u16, u16),
    pub w: u16,
    pub h: u16,
}

pub struct App {
    pub editor: Editor,
    pub mode: Mode,
    pub status: String,
    pub caps: Caps,
    pub picker: Picker,
    pub images: HashMap<ImageKey, StatefulProtocol>,
    pub image_order: Vec<ImageKey>,
    pub zones: Zones,
    pub drag: Option<Drag>,
    pub thumb_press: Option<usize>,
    pub shape_kind: crate::model::element::ShapeKind,
    pub crop_mode: bool,
    pub quit: bool,
    pub last_click: Option<(u64, Instant)>,
    pub autosaved: Option<Instant>,
}

impl App {
    pub fn new(editor: Editor, picker: Picker, caps: Caps) -> Self {
        view::configure(caps.color, caps.plain);
        let status = if editor.recovered {
            "Recovered autosave".to_owned()
        } else {
            "Ready".to_owned()
        };
        Self {
            editor,
            mode: Mode::Normal,
            status,
            caps,
            picker,
            images: HashMap::new(),
            image_order: Vec::new(),
            zones: Zones::default(),
            drag: None,
            thumb_press: None,
            shape_kind: crate::model::element::ShapeKind::Rectangle,
            crop_mode: false,
            quit: false,
            last_click: None,
            autosaved: None,
        }
    }

    pub fn clear_images(&mut self) {
        self.images.clear();
        self.image_order.clear();
    }
}
