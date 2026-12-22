//! Font discovery helpers for custom fonts stored in `data/fonts/`.

use renet_engine::storage::{Storage, TYPE_ALL};

const DEFAULT_INDEX_FONTS: [&str; 4] = [
    "DejaVuSans.ttf",
    "Font_Awesome_6_Free-Solid-900.otf",
    "GlowSansJ-Compressed-Book.otf",
    "SourceHanSans.ttc",
];

/// Lists extra font files in `fonts/` outside the base `fonts/index.json`
/// set, sorted by filename.
pub fn discover_extra_font_files(storage: &Storage) -> Vec<String> {
    let mut files = Vec::new();
    storage.list_directory(TYPE_ALL, "fonts", &mut |name, is_dir, _| {
        if is_dir || DEFAULT_INDEX_FONTS.contains(&name) {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc") {
            files.push(name.to_owned());
        }
        false
    });
    files.sort();
    files
}
