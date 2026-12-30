//! Extended ReNet editor features: overlays, tools, panels, and state.

pub mod overlays;
pub mod panels;
pub mod tools;

use std::collections::HashSet;
use std::rc::Rc;

use renet_extented::EditorExtConfig;
use renet_extented::features::editor_ext::geometry::BrushGeomTool;
use renet_extented::features::editor_ext::linter::LintFinding;
use renet_graphics::ColorRgba;
use renet_ui::LineInput;

use crate::mapitems::layer::LayerRef;

/// Unique key identifying a layer instance for editor-only locks.
pub fn layer_lock_key(layer: &LayerRef) -> usize {
    Rc::as_ptr(layer) as usize
}

/// Persistent editor-extension state owned by `Editor`.
pub struct EditorExtState {
    pub cfg: EditorExtConfig,

    // Brush geometry + live mirror
    pub tool: BrushGeomTool,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub geom_dragging: bool,
    pub geom_start_tile: (i32, i32),
    pub geom_end_tile: (i32, i32),

    // Layer lock tracking
    pub locked_layers: HashSet<usize>,

    // Map Linter
    pub linter_open: bool,
    pub linter_findings: Vec<LintFinding>,
    pub linter_scroll: usize,
    pub linter_filter: usize,

    // Find / Replace & Number Shift
    pub replace_open: bool,
    pub replace_find_input: LineInput,
    pub replace_with_input: LineInput,
    pub shift_delta_input: LineInput,
    pub replace_status: String,

    // Quad Tools (Align / Gradient)
    pub quad_tools_open: bool,
    pub grad_color_a: ColorRgba,
    pub grad_color_b: ColorRgba,
    pub grad_radial: bool,

    // Envelope presets
    pub env_presets_open: bool,

    // Command Palette (Ctrl+P)
    pub palette_open: bool,
    pub palette_query: LineInput,
    pub palette_selected: usize,
    pub palette_just_opened: bool,

    // Minimap navigation drag state
    pub minimap_dragging: bool,

    // Pending test-server teleport tile (consumable by GameClient)
    pub pending_test_tile: Option<(i32, i32)>,
}

impl Default for EditorExtState {
    fn default() -> Self {
        let replace_find_input = LineInput::with_size(16);
        replace_find_input.set("1");
        let replace_with_input = LineInput::with_size(16);
        replace_with_input.set("0");
        let shift_delta_input = LineInput::with_size(16);
        shift_delta_input.set("1");

        Self {
            cfg: EditorExtConfig::default(),
            tool: BrushGeomTool::Normal,
            mirror_x: false,
            mirror_y: false,
            geom_dragging: false,
            geom_start_tile: (0, 0),
            geom_end_tile: (0, 0),
            locked_layers: HashSet::new(),
            linter_open: false,
            linter_findings: Vec::new(),
            linter_scroll: 0,
            linter_filter: 0,
            replace_open: false,
            replace_find_input,
            replace_with_input,
            shift_delta_input,
            replace_status: String::new(),
            quad_tools_open: false,
            grad_color_a: ColorRgba::new(0.25, 0.72, 1.0, 1.0),
            grad_color_b: ColorRgba::new(0.95, 0.35, 0.65, 1.0),
            grad_radial: false,
            env_presets_open: false,
            palette_open: false,
            palette_query: LineInput::with_size(64),
            palette_selected: 0,
            palette_just_opened: false,
            minimap_dragging: false,
            pending_test_tile: None,
        }
    }
}

impl EditorExtState {
    pub fn is_layer_locked(&self, layer: &LayerRef) -> bool {
        self.locked_layers.contains(&layer_lock_key(layer)) || layer.borrow().readonly
    }

    pub fn toggle_layer_lock(&mut self, layer: &LayerRef) {
        let key = layer_lock_key(layer);
        let next = !self.locked_layers.contains(&key);
        if next {
            self.locked_layers.insert(key);
        } else {
            self.locked_layers.remove(&key);
        }
        layer.borrow_mut().readonly = next;
    }
}
