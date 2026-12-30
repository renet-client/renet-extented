//! Modular map-editor extensions for ReNet Extented.

pub mod backups;
pub mod geometry;
pub mod links;
pub mod linter;
pub mod palette;
pub mod physics;
pub mod quad_env;

use crate::config::ExtentedConfig;

pub const EDITOR_LINKS_OFF: i32 = 0;
pub const EDITOR_LINKS_HOVER: i32 = 1;
pub const EDITOR_LINKS_ALL: i32 = 2;

/// Snapshot of editor extension toggles and sliders passed to `renet-editor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorExtConfig {
    pub linter: bool,
    pub links_mode: i32,
    pub physics_ruler: bool,
    pub test_from_cursor: bool,
    pub brush_tools: bool,
    pub quad_tools: bool,
    pub minimap: bool,
    pub minimap_size: i32,
    pub minimap_alpha: i32,
    pub command_palette: bool,
    pub backups: bool,
    pub backup_count: i32,
}

impl Default for EditorExtConfig {
    fn default() -> Self {
        Self::from_extented(&ExtentedConfig::default())
    }
}

impl EditorExtConfig {
    pub fn from_extented(cfg: &ExtentedConfig) -> Self {
        Self {
            linter: cfg.editor_linter != 0,
            links_mode: cfg.editor_links.clamp(0, 2),
            physics_ruler: cfg.editor_physics_ruler != 0,
            test_from_cursor: cfg.editor_test_cursor != 0,
            brush_tools: cfg.editor_brush_tools != 0,
            quad_tools: cfg.editor_quad_tools != 0,
            minimap: cfg.editor_minimap != 0,
            minimap_size: cfg.editor_minimap_size.clamp(90, 260),
            minimap_alpha: cfg.editor_minimap_alpha.clamp(25, 95),
            command_palette: cfg.editor_command_palette != 0,
            backups: cfg.editor_backups != 0,
            backup_count: cfg.editor_backup_count.clamp(1, 20),
        }
    }
}
