//! Rotating editor map backup path planning and pruning.

use std::time::{SystemTime, UNIX_EPOCH};

pub const BACKUP_DIR_REL: &str = "maps/backups";

pub fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Builds a sanitized backup file name relative to storage save directory.
pub fn build_backup_path(map_name: &str, unix_secs: u64) -> String {
    let stem = sanitize_stem(map_name);
    format!("{BACKUP_DIR_REL}/{stem}_{unix_secs}.map")
}

/// Returns filenames inside `BACKUP_DIR_REL` belonging to `map_name` that exceed `max_keep`.
pub fn plan_backup_prune(existing_files: &[String], map_name: &str, max_keep: usize) -> Vec<String> {
    let keep = max_keep.max(1);
    let prefix = format!("{}_", sanitize_stem(map_name));
    let mut matching: Vec<String> = existing_files
        .iter()
        .filter(|name| name.starts_with(&prefix) && name.ends_with(".map"))
        .cloned()
        .collect();
    matching.sort();
    if matching.len() <= keep {
        return Vec::new();
    }
    let remove_count = matching.len() - keep;
    matching.into_iter().take(remove_count).collect()
}

fn sanitize_stem(raw: &str) -> String {
    let trimmed = raw.trim();
    let base = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("unnamed");
    let no_ext = base.strip_suffix(".map").unwrap_or(base);
    let mut clean: String = no_ext
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        clean.push_str("unnamed");
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prunes_oldest_backups_beyond_max_keep() {
        let files = vec![
            "my_map_100.map".to_owned(),
            "my_map_300.map".to_owned(),
            "my_map_200.map".to_owned(),
            "other_50.map".to_owned(),
        ];
        let to_del = plan_backup_prune(&files, "maps/my_map.map", 2);
        assert_eq!(to_del, vec!["my_map_100.map".to_owned()]);
    }
}
