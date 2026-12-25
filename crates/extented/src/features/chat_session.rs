//! Per-session temporary chat log storage and chat feed scrollbar geometry/state.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use renet_engine::storage::{IOFLAG_APPEND, IOFLAG_WRITE, Storage, TYPE_SAVE};

pub const CHAT_SCROLLBAR_LEFT: i32 = 0;
pub const CHAT_SCROLLBAR_RIGHT: i32 = 1;
pub const CHAT_SCROLLBAR_WIDTH: f32 = 2.4;
pub const CHAT_SCROLLBAR_LEFT_SHIFT: f32 = 5.5;

const CHAT_SESSION_DIR: &str = "temp";
const CHAT_SESSION_PREFIX: &str = "chat_session_";
const CHAT_SESSION_MAGIC: &str = "RENET_CHAT_SESSION_V1";
const STALE_FILE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

static NEXT_SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

/// Lightweight metadata for one chat message persisted during a server session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatSessionRecord {
    pub client_id: i32,
    pub team_number: i32,
    pub name_color: i32,
    pub friend: bool,
    pub highlighted: bool,
    pub custom_color: Option<u32>,
    pub times_repeated: i32,
    pub time: i64,
    pub skin_name: String,
    pub use_custom_color: bool,
    pub color_body: u32,
    pub color_feet: u32,
    pub name: String,
    pub text: String,
}

impl ChatSessionRecord {
    fn encode_line(&self) -> String {
        let custom = self
            .custom_color
            .map_or_else(|| "-".to_owned(), |c| c.to_string());
        format!(
            "M\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            self.client_id,
            self.team_number,
            self.name_color,
            u8::from(self.friend),
            u8::from(self.highlighted),
            custom,
            self.times_repeated,
            self.time,
            u8::from(self.use_custom_color),
            self.color_body,
            self.color_feet,
            escape_field(&self.skin_name),
            escape_field(&self.name),
            escape_field(&self.text),
        )
    }

    fn decode_line(line: &str) -> Option<Self> {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() != 15 || p[0] != "M" {
            return None;
        }
        let custom_color = if p[6] == "-" {
            None
        } else {
            Some(p[6].parse().ok()?)
        };
        Some(Self {
            client_id: p[1].parse().ok()?,
            team_number: p[2].parse().ok()?,
            name_color: p[3].parse().ok()?,
            friend: p[4] == "1",
            highlighted: p[5] == "1",
            custom_color,
            times_repeated: p[7].parse().ok()?,
            time: p[8].parse().ok()?,
            use_custom_color: p[9] == "1",
            color_body: p[10].parse().ok()?,
            color_feet: p[11].parse().ok()?,
            skin_name: unescape_field(p[12]),
            name: unescape_field(p[13]),
            text: unescape_field(p[14]),
        })
    }
}

/// Manages the active server session's temporary chat file and verifies ownership before reads.
#[derive(Debug, Default)]
pub struct ChatSessionStore {
    session_id: String,
    server_addr: String,
    rel_path: Option<String>,
    abs_path: Option<String>,
    total_count: usize,
}

impl ChatSessionStore {
    pub fn is_active(&self) -> bool {
        !self.session_id.is_empty()
    }

    pub fn server_addr(&self) -> &str {
        &self.server_addr
    }

    pub fn total_count(&self) -> usize {
        self.total_count
    }

    pub fn abs_path(&self) -> Option<&str> {
        self.abs_path.as_deref()
    }

    /// Starts a fresh temp-backed session bound to `server_addr`, deleting any prior one.
    pub fn begin_session(&mut self, storage: &Storage, server_addr: &str) {
        self.end_session(Some(storage));
        sweep_stale_session_files(storage);

        let pid = std::process::id();
        let seq = NEXT_SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let session_id = format!("{pid}-{ms}-{seq}");
        let rel_path = format!("{CHAT_SESSION_DIR}/{CHAT_SESSION_PREFIX}{pid}_{seq}.tmp");

        storage.create_folder(CHAT_SESSION_DIR, TYPE_SAVE);
        let Some((mut file, abs_path)) = storage.open_file(&rel_path, IOFLAG_WRITE, TYPE_SAVE)
        else {
            return;
        };
        let header = format!(
            "{CHAT_SESSION_MAGIC}\t{}\t{}\n",
            escape_field(&session_id),
            escape_field(server_addr)
        );
        if file.write_all(header.as_bytes()).is_err() || file.flush().is_err() {
            let _ = storage.remove_file(&rel_path, TYPE_SAVE);
            return;
        }
        self.session_id = session_id;
        self.server_addr = server_addr.to_owned();
        self.rel_path = Some(rel_path);
        self.abs_path = Some(abs_path);
        self.total_count = 0;
    }

    /// Appends a new chat record to the active session's temp file.
    pub fn push_record(&mut self, storage: &Storage, record: &ChatSessionRecord) {
        let Some(rel_path) = self.rel_path.as_deref() else {
            return;
        };
        let Some((mut file, _)) = storage.open_file(rel_path, IOFLAG_APPEND, TYPE_SAVE) else {
            return;
        };
        let line = record.encode_line();
        if file.write_all(line.as_bytes()).is_ok() {
            self.total_count += 1;
        }
    }

    /// Records a repeat-count update for the newest message in the session file.
    pub fn bump_repeat(&mut self, storage: &Storage, times_repeated: i32, time: i64) {
        if self.total_count == 0 {
            return;
        }
        let Some(rel_path) = self.rel_path.as_deref() else {
            return;
        };
        let Some((mut file, _)) = storage.open_file(rel_path, IOFLAG_APPEND, TYPE_SAVE) else {
            return;
        };
        let line = format!("R\t{times_repeated}\t{time}\n");
        let _ = file.write_all(line.as_bytes());
    }

    /// Reads the older `[0..older_end]` records only if the temp file header matches this session.
    pub fn load_older_records(&self, keep_tail: usize) -> Vec<ChatSessionRecord> {
        let Some(path) = self.abs_path.as_deref() else {
            return Vec::new();
        };
        if self.total_count <= keep_tail || self.session_id.is_empty() {
            return Vec::new();
        }
        let Ok(file) = fs::File::open(path) else {
            return Vec::new();
        };
        let mut lines = BufReader::new(file).lines();
        let Some(Ok(header)) = lines.next() else {
            return Vec::new();
        };
        if !verify_header(&header, &self.session_id, &self.server_addr) {
            return Vec::new();
        }

        let mut parsed = Vec::with_capacity(self.total_count);
        for line in lines.map_while(Result::ok) {
            if let Some(rec) = ChatSessionRecord::decode_line(&line) {
                parsed.push(rec);
            } else if let Some(rest) = line.strip_prefix("R\t")
                && let Some((rep_s, time_s)) = rest.split_once('\t')
                && let (Ok(rep), Ok(ts), Some(last)) =
                    (rep_s.parse::<i32>(), time_s.parse::<i64>(), parsed.last_mut())
            {
                last.times_repeated = rep;
                last.time = ts;
            }
        }
        let older_len = parsed.len().saturating_sub(keep_tail);
        parsed.truncate(older_len);
        parsed
    }

    /// Deletes the active temporary session file and clears state.
    pub fn end_session(&mut self, storage: Option<&Storage>) {
        if let Some(rel) = self.rel_path.take()
            && let Some(st) = storage
        {
            st.remove_file(&rel, TYPE_SAVE);
        }
        if let Some(abs) = self.abs_path.take() {
            let _ = fs::remove_file(abs);
        }
        self.session_id.clear();
        self.server_addr.clear();
        self.total_count = 0;
    }
}

impl Drop for ChatSessionStore {
    fn drop(&mut self) {
        self.end_session(None);
    }
}

/// Interactive smooth scroll state for the chat feed.
#[derive(Clone, Debug, Default)]
pub struct ChatScrollState {
    pub target: f32,
    pub current: f32,
    pub max_scroll: f32,
    pub dragging: bool,
    pub drag_grab_offset: f32,
    pub hovered: bool,
    pub scrollbar_rect: Option<(f32, f32, f32, f32)>,
    pub thumb_rect: Option<(f32, f32, f32, f32)>,
    pub area_rect: Option<(f32, f32, f32, f32)>,
}

impl ChatScrollState {
    pub fn reset(&mut self) {
        self.target = 0.0;
        self.current = 0.0;
        self.max_scroll = 0.0;
        self.dragging = false;
        self.drag_grab_offset = 0.0;
        self.hovered = false;
        self.scrollbar_rect = None;
        self.thumb_rect = None;
        self.area_rect = None;
    }

    pub fn tick(&mut self, dt: f32) {
        self.max_scroll = self.max_scroll.max(0.0);
        self.target = self.target.clamp(0.0, self.max_scroll);
        if self.dragging {
            self.current = self.target;
            return;
        }
        let k = 1.0 - (-18.0 * dt.clamp(0.0, 0.05)).exp();
        self.current = (self.current + (self.target - self.current) * k).clamp(0.0, self.max_scroll);
        if (self.target - self.current).abs() < 0.02 {
            self.current = self.target;
        }
    }

    pub fn wheel_step(&mut self, delta_px: f32, up: bool) {
        if self.max_scroll <= 0.5 {
            self.target = 0.0;
            return;
        }
        let delta = if up { delta_px } else { -delta_px };
        self.target = (self.target + delta).clamp(0.0, self.max_scroll);
    }

    /// Preserves the user's reading position when a new message arrives while scrolled up.
    pub fn on_new_line(&mut self, added_height: f32) {
        if self.target > 0.5 && added_height > 0.0 {
            self.target += added_height;
            self.current += added_height;
        }
    }

    /// Maps a pointer Y coordinate inside the scrollbar track to `[0.0, max_scroll]`.
    pub fn set_from_pointer_y(&mut self, py: f32) {
        let (Some((_, ty, _, th)), Some((_, _, _, thumb_h))) =
            (self.scrollbar_rect, self.thumb_rect)
        else {
            return;
        };
        let travel = (th - thumb_h).max(0.0);
        if travel <= 0.001 || self.max_scroll <= 0.001 {
            self.target = 0.0;
            self.current = 0.0;
            return;
        }
        let top_rel = (py - self.drag_grab_offset - ty).clamp(0.0, travel);
        // Bottom of track = 0.0 (newest), top of track = max_scroll (oldest).
        let frac = 1.0 - (top_rel / travel);
        self.target = (frac * self.max_scroll).clamp(0.0, self.max_scroll);
        self.current = self.target;
    }
}

/// Computes `(x, y, w, h)` for the scrollbar thumb when content exceeds `viewport_h`.
pub fn compute_chat_scrollbar_thumb(
    track: (f32, f32, f32, f32),
    total_h: f32,
    viewport_h: f32,
    scroll: f32,
) -> Option<(f32, f32, f32, f32)> {
    let max_scroll = total_h - viewport_h;
    if max_scroll <= 0.5 || viewport_h <= 1.0 || track.3 <= 2.0 {
        return None;
    }
    let (tx, ty, tw, th) = track;
    let min_thumb = 10.0f32.min(th * 0.6);
    let thumb_h = (th * (viewport_h / total_h)).clamp(min_thumb, th);
    let travel = (th - thumb_h).max(0.0);
    let frac = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb_y = ty + (1.0 - frac) * travel;
    Some((tx, thumb_y, tw, thumb_h))
}

fn verify_header(line: &str, expected_session: &str, expected_server: &str) -> bool {
    let mut parts = line.split('\t');
    let Some(magic) = parts.next() else {
        return false;
    };
    let Some(sid) = parts.next() else {
        return false;
    };
    let Some(srv) = parts.next() else {
        return false;
    };
    parts.next().is_none()
        && magic == CHAT_SESSION_MAGIC
        && unescape_field(sid) == expected_session
        && unescape_field(srv) == expected_server
}

fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn sweep_stale_session_files(storage: &Storage) {
    let now = SystemTime::now();
    let mut to_remove = Vec::new();
    storage.list_directory(TYPE_SAVE, CHAT_SESSION_DIR, &mut |name, is_dir, _| {
        if !is_dir && name.starts_with(CHAT_SESSION_PREFIX) && name.ends_with(".tmp") {
            to_remove.push(format!("{CHAT_SESSION_DIR}/{name}"));
        }
        false
    });
    for rel in to_remove {
        let abs = storage.get_complete_path(TYPE_SAVE, &rel);
        let stale = fs::metadata(&abs)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age > STALE_FILE_AGE);
        if stale {
            let _ = storage.remove_file(&rel, TYPE_SAVE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use renet_engine::storage::Storage;
    use std::path::PathBuf;

    fn test_storage(tag: &str) -> (Storage, PathBuf) {
        let dir = std::env::temp_dir().join(format!("renet_chat_sess_{}_{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data/mapres")).expect("create temp storage dir");
        let argv0 = dir.join("renet");
        let storage = Storage::create_temp(dir.to_str().unwrap(), &[argv0.to_str().unwrap()])
            .expect("create temp storage");
        (storage, dir)
    }

    #[test]
    fn session_store_binds_server_verifies_header_and_deletes_on_exit() {
        let (storage, dir) = test_storage("lifecycle");
        let mut store = ChatSessionStore::default();
        store.begin_session(&storage, "127.0.0.1:8303");
        assert!(store.is_active());
        let path = store.abs_path().unwrap().to_owned();
        assert!(fs::metadata(&path).is_ok());

        for i in 0..5 {
            store.push_record(
                &storage,
                &ChatSessionRecord {
                    client_id: 1,
                    team_number: 0,
                    name_color: -2,
                    friend: false,
                    highlighted: false,
                    custom_color: None,
                    times_repeated: 0,
                    time: i,
                    skin_name: "default".to_owned(),
                    use_custom_color: false,
                    color_body: 0,
                    color_feet: 0,
                    name: "Alice".to_owned(),
                    text: format!("line\t{i}"),
                },
            );
        }
        store.bump_repeat(&storage, 2, 99);
        let older = store.load_verified_records_with_keep_tail(2);
        assert_eq!(older.len(), 3);
        assert_eq!(older[0].text, "line\t0");

        // Mismatched server binding must refuse to return fake history.
        store.server_addr = "other.example:8303".to_owned();
        assert!(store.load_older_records(2).is_empty());
        store.server_addr = "127.0.0.1:8303".to_owned();

        store.end_session(Some(&storage));
        assert!(fs::metadata(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scrollbar_thumb_tracks_bottom_to_top() {
        let track = (210.0, 50.0, 2.4, 200.0);
        assert!(compute_chat_scrollbar_thumb(track, 180.0, 200.0, 0.0).is_none());

        let bottom = compute_chat_scrollbar_thumb(track, 400.0, 200.0, 0.0).unwrap();
        let top = compute_chat_scrollbar_thumb(track, 400.0, 200.0, 200.0).unwrap();
        assert!((top.1 - 50.0).abs() < 0.01);
        assert!((bottom.1 + bottom.3 - 250.0).abs() < 0.01);
    }
}

#[cfg(test)]
impl ChatSessionStore {
    fn load_verified_records_with_keep_tail(&self, keep_tail: usize) -> Vec<ChatSessionRecord> {
        self.load_older_records(keep_tail)
    }
}
