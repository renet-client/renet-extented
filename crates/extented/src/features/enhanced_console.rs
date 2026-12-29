//! Enhanced console helpers: syntax highlighting, smart history, inline
//! autocomplete, layout correction, persistent history, and popup/context state.

use std::io::Write;

use renet_engine::storage::{IOFLAG_WRITE, Storage, TYPE_SAVE};
use renet_graphics::{ColorRgba, Vec2};
use renet_text::TextColorSplit;
use renet_ui::UiRect;

use super::enhanced_chat::map_token_from_layout;

pub const CONSOLE_HISTORY_FILENAME: &str = "renet_console_history.txt";
pub const MAX_SAVED_CONSOLE_HISTORY: usize = 300;
pub const MAX_CONSOLE_POPUP_ROWS: usize = 9;

const COLOR_CMD_VALID: ColorRgba = ColorRgba::new(0.42, 0.92, 0.56, 1.0);
const COLOR_VAR_VALID: ColorRgba = ColorRgba::new(0.42, 0.84, 0.98, 1.0);
const COLOR_CMD_UNKNOWN: ColorRgba = ColorRgba::new(1.0, 0.45, 0.45, 1.0);
const COLOR_CMD_LAYOUT_HINT: ColorRgba = ColorRgba::new(0.95, 0.72, 0.35, 1.0);
const COLOR_STRING: ColorRgba = ColorRgba::new(1.0, 0.80, 0.42, 1.0);
const COLOR_STRING_UNCLOSED: ColorRgba = ColorRgba::new(1.0, 0.55, 0.30, 1.0);
const COLOR_NUMBER: ColorRgba = ColorRgba::new(0.52, 0.76, 1.0, 1.0);
const COLOR_KEY: ColorRgba = ColorRgba::new(0.95, 0.88, 0.48, 1.0);
const COLOR_SEMICOLON: ColorRgba = ColorRgba::new(0.68, 0.72, 0.78, 1.0);
const COLOR_COMMENT: ColorRgba = ColorRgba::new(0.55, 0.58, 0.62, 1.0);
const COLOR_DEFAULT_ARG: ColorRgba = ColorRgba::new(0.92, 0.93, 0.96, 1.0);

const COLOR_LOG_PROMPT: ColorRgba = ColorRgba::new(0.55, 0.85, 1.0, 1.0);
const COLOR_LOG_TIMESTAMP: ColorRgba = ColorRgba::new(0.52, 0.56, 0.62, 1.0);
const COLOR_LOG_TAG: ColorRgba = ColorRgba::new(0.55, 0.80, 0.98, 1.0);
const COLOR_LOG_ERROR: ColorRgba = ColorRgba::new(1.0, 0.42, 0.42, 1.0);
const COLOR_LOG_WARN: ColorRgba = ColorRgba::new(1.0, 0.78, 0.35, 1.0);
const COLOR_LOG_SUCCESS: ColorRgba = ColorRgba::new(0.45, 0.92, 0.58, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleTokenKind {
    Command,
    Variable,
    Unknown,
}

/// Abstracts console command and config-variable lookup for syntax highlighting.
pub trait ConsoleTokenLookup {
    fn classify(&self, name: &str) -> ConsoleTokenKind;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RawTokKind {
    Word,
    String { closed: bool },
    Semicolon,
    Comment,
}

#[derive(Clone, Copy, Debug)]
struct RawTok {
    start: usize,
    end: usize,
    kind: RawTokKind,
}

fn tokenize_command_line(line: &str) -> Vec<RawTok> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    if bytes.starts_with(b"mc;") {
        out.push(RawTok {
            start: 0,
            end: 2,
            kind: RawTokKind::Word,
        });
        out.push(RawTok {
            start: 2,
            end: 3,
            kind: RawTokKind::Semicolon,
        });
        i = 3;
    }

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        if bytes[i] == b';' {
            out.push(RawTok {
                start: i,
                end: i + 1,
                kind: RawTokKind::Semicolon,
            });
            i += 1;
            continue;
        }

        if bytes[i] == b'#' {
            out.push(RawTok {
                start: i,
                end: bytes.len(),
                kind: RawTokKind::Comment,
            });
            break;
        }

        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            out.push(RawTok {
                start,
                end: i,
                kind: RawTokKind::String { closed },
            });
            continue;
        }

        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b';'
            && bytes[i] != b'"'
        {
            i += 1;
        }
        out.push(RawTok {
            start,
            end: i,
            kind: RawTokKind::Word,
        });
    }

    out
}

fn is_numeric_or_color_token(token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    if let Some(hex) = token.strip_prefix('$') {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let body = token
        .strip_prefix('-')
        .or_else(|| token.strip_prefix('+'))
        .unwrap_or(token);
    if body.is_empty() {
        return false;
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    for b in body.bytes() {
        if b.is_ascii_digit() {
            saw_digit = true;
        } else if b == b'.' && !saw_dot {
            saw_dot = true;
        } else {
            return false;
        }
    }
    saw_digit
}

fn is_key_arg_command(cmd_lower: &str) -> bool {
    matches!(cmd_lower, "bind" | "binds" | "unbind")
}

fn is_command_arg_command(cmd_lower: &str, arg_index: usize) -> bool {
    match cmd_lower {
        "toggle" | "+toggle" | "reset" | "echo_config" | "access_level" => arg_index == 0,
        _ => false,
    }
}

fn push_split(out: &mut Vec<TextColorSplit>, start: usize, end: usize, color: ColorRgba) {
    if end > start {
        out.push(TextColorSplit::new(start as i32, (end - start) as i32, color));
    }
}

/// Builds sorted, non-overlapping syntax highlight splits for a console input line.
pub fn highlight_console_input(
    line: &str,
    lookup: &dyn ConsoleTokenLookup,
    reverse_map: &[(char, char)],
    fix_layout: bool,
) -> Vec<TextColorSplit> {
    if line.is_empty() {
        return Vec::new();
    }
    let tokens = tokenize_command_line(line);
    let mut splits = Vec::with_capacity(tokens.len());
    let mut expect_cmd = true;
    let mut current_cmd_lower = String::new();
    let mut arg_index = 0usize;

    for tok in tokens {
        let text = &line[tok.start..tok.end];
        match tok.kind {
            RawTokKind::Semicolon => {
                push_split(&mut splits, tok.start, tok.end, COLOR_SEMICOLON);
                expect_cmd = true;
                current_cmd_lower.clear();
                arg_index = 0;
            }
            RawTokKind::Comment => {
                push_split(&mut splits, tok.start, tok.end, COLOR_COMMENT);
            }
            RawTokKind::String { closed } => {
                let color = if closed {
                    COLOR_STRING
                } else {
                    COLOR_STRING_UNCLOSED
                };
                push_split(&mut splits, tok.start, tok.end, color);
                expect_cmd = false;
                arg_index += 1;
            }
            RawTokKind::Word => {
                if expect_cmd {
                    let kind = lookup.classify(text);
                    let color = match kind {
                        ConsoleTokenKind::Command => COLOR_CMD_VALID,
                        ConsoleTokenKind::Variable => COLOR_VAR_VALID,
                        ConsoleTokenKind::Unknown => {
                            if fix_layout && !reverse_map.is_empty() {
                                let mapped = map_token_from_layout(text, reverse_map);
                                match lookup.classify(&mapped) {
                                    ConsoleTokenKind::Command | ConsoleTokenKind::Variable => {
                                        COLOR_CMD_LAYOUT_HINT
                                    }
                                    ConsoleTokenKind::Unknown => COLOR_CMD_UNKNOWN,
                                }
                            } else {
                                COLOR_CMD_UNKNOWN
                            }
                        }
                    };
                    push_split(&mut splits, tok.start, tok.end, color);
                    current_cmd_lower = text.to_ascii_lowercase();
                    expect_cmd = false;
                    arg_index = 0;
                } else {
                    let color = if is_key_arg_command(&current_cmd_lower) && arg_index == 0 {
                        COLOR_KEY
                    } else if is_command_arg_command(&current_cmd_lower, arg_index) {
                        match lookup.classify(text) {
                            ConsoleTokenKind::Command => COLOR_CMD_VALID,
                            ConsoleTokenKind::Variable => COLOR_VAR_VALID,
                            ConsoleTokenKind::Unknown => COLOR_DEFAULT_ARG,
                        }
                    } else if is_numeric_or_color_token(text) {
                        COLOR_NUMBER
                    } else {
                        COLOR_DEFAULT_ARG
                    };
                    push_split(&mut splits, tok.start, tok.end, color);
                    arg_index += 1;
                }
            }
        }
    }

    splits
}

fn timestamp_prefix_len(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    if b.len() >= 11
        && b[0] == b'['
        && b[3] == b':'
        && b[6] == b':'
        && b[9] == b']'
        && b[10] == b' '
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && b[4].is_ascii_digit()
        && b[5].is_ascii_digit()
        && b[7].is_ascii_digit()
        && b[8].is_ascii_digit()
    {
        Some(11)
    } else {
        None
    }
}

fn offset_splits(splits: &mut [TextColorSplit], delta: usize) {
    for s in splits {
        s.char_index += delta as i32;
    }
}

fn tag_prefix_end(s: &str) -> Option<usize> {
    if !s.starts_with('[') {
        return None;
    }
    let close = s[1..].find(']')? + 1;
    if close > 1 && close < 32 {
        Some(close + 1)
    } else {
        None
    }
}

/// Builds syntax & log-level highlight splits for a console backlog line.
pub fn highlight_console_output(
    line: &str,
    lookup: &dyn ConsoleTokenLookup,
) -> Vec<TextColorSplit> {
    if line.is_empty() {
        return Vec::new();
    }
    let mut splits = Vec::new();
    let mut rest_start = 0usize;

    if let Some(ts_end) = timestamp_prefix_len(line) {
        push_split(&mut splits, 0, ts_end - 1, COLOR_LOG_TIMESTAMP);
        rest_start = ts_end;
    }

    let rest = &line[rest_start..];
    if let Some(cmd_part) = rest.strip_prefix("> ") {
        push_split(&mut splits, rest_start, rest_start + 2, COLOR_LOG_PROMPT);
        let mut cmd_splits = highlight_console_input(cmd_part, lookup, &[], false);
        offset_splits(&mut cmd_splits, rest_start + 2);
        splits.extend(cmd_splits);
        return splits;
    }

    let mut body_start = rest_start;
    if let Some(tag_end) = tag_prefix_end(rest) {
        push_split(
            &mut splits,
            rest_start,
            rest_start + tag_end,
            COLOR_LOG_TAG,
        );
        body_start = rest_start + tag_end;
    }

    let body = &line[body_start..];
    let body_trimmed = body.trim_start();
    let lead = body.len() - body_trimmed.len();
    let lower = body_trimmed.to_ascii_lowercase();

    if lower.starts_with("no such command")
        || lower.starts_with("error")
        || lower.starts_with("failed")
        || lower.contains("invalid ")
    {
        push_split(&mut splits, body_start + lead, line.len(), COLOR_LOG_ERROR);
    } else if lower.starts_with("warn") || lower.starts_with("unknown ") {
        push_split(&mut splits, body_start + lead, line.len(), COLOR_LOG_WARN);
    } else if let Some(val_off) = body.find("Value:") {
        let label_end = body_start + val_off + "Value:".len();
        push_split(&mut splits, body_start + val_off, label_end, COLOR_LOG_SUCCESS);
        if label_end < line.len() {
            push_split(&mut splits, label_end, line.len(), COLOR_VAR_VALID);
        }
    }

    splits
}

/// Merges `overlay` splits (e.g. search matches) over `base` splits (e.g. syntax
/// highlighting), keeping the output sorted, non-overlapping, and with `length > 0`.
pub fn merge_color_splits(
    base: &[TextColorSplit],
    overlay: &[TextColorSplit],
) -> Vec<TextColorSplit> {
    if overlay.is_empty() {
        return base.iter().copied().filter(|s| s.length > 0).collect();
    }
    if base.is_empty() {
        return overlay.iter().copied().filter(|s| s.length > 0).collect();
    }

    let mut bounds = Vec::with_capacity((base.len() + overlay.len()) * 2);
    for s in base.iter().chain(overlay.iter()) {
        if s.length > 0 && s.char_index >= 0 {
            bounds.push(s.char_index);
            bounds.push(s.char_index + s.length);
        }
    }
    bounds.sort_unstable();
    bounds.dedup();
    if bounds.len() < 2 {
        return Vec::new();
    }

    let color_at = |splits: &[TextColorSplit], pos: i32| -> Option<ColorRgba> {
        splits
            .iter()
            .rev()
            .find(|s| s.length > 0 && s.char_index >= 0 && pos >= s.char_index && pos < s.char_index + s.length)
            .map(|s| s.color)
    };

    let mut out: Vec<TextColorSplit> = Vec::new();
    for pair in bounds.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b <= a {
            continue;
        }
        let color = color_at(overlay, a).or_else(|| color_at(base, a));
        let Some(c) = color else {
            continue;
        };
        if let Some(last) = out.last_mut()
            && last.char_index + last.length == a
            && last.color == c
        {
            last.length += b - a;
        } else {
            out.push(TextColorSplit::new(a, b - a, c));
        }
    }
    out
}

/// Prepends `[HH:MM:SS] ` to a console line if `timestamp` is non-empty.
pub fn prepend_console_timestamp(line: &str, hh_mm_ss: &str) -> String {
    if hh_mm_ss.is_empty() {
        line.to_owned()
    } else {
        format!("[{hh_mm_ss}] {line}")
    }
}

/// Strips an optional `[HH:MM:SS] ` timestamp prefix and/or `> ` prompt prefix for re-inserting commands.
pub fn extract_console_command_from_line(line: &str) -> Option<String> {
    let rest = match timestamp_prefix_len(line) {
        Some(len) => &line[len..],
        None => line,
    };
    rest.strip_prefix("> ").map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Finds a case-insensitive prefix match in `target` and returns the remaining suffix.
fn case_insensitive_suffix<'a>(candidate: &'a str, prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() || candidate.len() <= prefix.len() {
        return None;
    }
    let mut cand_chars = candidate.char_indices();
    let mut pref_chars = prefix.chars();
    let matched_end;
    loop {
        match (pref_chars.next(), cand_chars.next()) {
            (None, Some((idx, _))) => {
                matched_end = idx;
                break;
            }
            (None, None) => return None,
            (Some(_), None) => return None,
            (Some(pc), Some((_, cc))) => {
                if !pc.to_lowercase().eq(cc.to_lowercase()) {
                    return None;
                }
            }
        }
    }
    let suffix = &candidate[matched_end..];
    (!suffix.is_empty()).then_some(suffix)
}

/// Computes inline ghost-text autocomplete suffix from history (priority) or active completions.
pub fn find_inline_autocomplete(
    input: &str,
    cursor_at_end: bool,
    history_entries: &[String],
    command_suggestions: &[String],
    argument_suggestions: &[String],
    arg_pos: i32,
) -> Option<String> {
    if !cursor_at_end || input.is_empty() {
        return None;
    }

    for entry in history_entries.iter().rev() {
        if let Some(suffix) = case_insensitive_suffix(entry, input) {
            return Some(suffix.to_owned());
        }
    }

    let cur_seg = input
        .rsplit_once([';', '"'])
        .map_or(input, |(_, tail)| tail)
        .trim_start();
    if !cur_seg.contains(' ') {
        for cmd in command_suggestions {
            if let Some(suffix) = case_insensitive_suffix(cmd, cur_seg) {
                return Some(suffix.to_owned());
            }
        }
    } else if arg_pos >= 0 && (arg_pos as usize) <= input.len() {
        let arg_prefix = input[arg_pos as usize..].trim_start();
        if !arg_prefix.is_empty() {
            for arg in argument_suggestions {
                if let Some(suffix) = case_insensitive_suffix(arg, arg_prefix) {
                    return Some(suffix.to_owned());
                }
            }
        }
    }

    None
}

/// Translates the active command token in `input` if it was typed in the wrong keyboard layout.
pub fn fix_console_command_layout(
    input: &str,
    lookup: &dyn ConsoleTokenLookup,
    reverse_map: &[(char, char)],
) -> Option<String> {
    if input.is_empty() || reverse_map.is_empty() {
        return None;
    }
    let tokens = tokenize_command_line(input);
    let mut expect_cmd = true;
    let mut out = String::with_capacity(input.len());
    let mut prev = 0usize;
    let mut any_changed = false;

    for tok in tokens {
        out.push_str(&input[prev..tok.start]);
        let word = &input[tok.start..tok.end];
        match tok.kind {
            RawTokKind::Semicolon => {
                out.push_str(word);
                expect_cmd = true;
            }
            RawTokKind::Word if expect_cmd => {
                expect_cmd = false;
                if lookup.classify(word) == ConsoleTokenKind::Unknown {
                    let mapped = map_token_from_layout(word, reverse_map);
                    if mapped != word && lookup.classify(&mapped) != ConsoleTokenKind::Unknown {
                        out.push_str(&mapped);
                        any_changed = true;
                    } else {
                        out.push_str(word);
                    }
                } else {
                    out.push_str(word);
                }
            }
            _ => {
                out.push_str(word);
                expect_cmd = false;
            }
        }
        prev = tok.end;
    }
    out.push_str(&input[prev..]);
    any_changed.then_some(out)
}

/// Resolves a console command prefix under layout mapping for completion suggestions.
pub fn resolve_console_completion_query(
    query: &str,
    lookup: &dyn ConsoleTokenLookup,
    reverse_map: &[(char, char)],
    fix_layout: bool,
) -> String {
    if !fix_layout || query.is_empty() || reverse_map.is_empty() {
        return query.to_owned();
    }
    if lookup.classify(query) != ConsoleTokenKind::Unknown {
        return query.to_owned();
    }
    let mapped = map_token_from_layout(query, reverse_map);
    if mapped != query && mapped.is_ascii() {
        mapped
    } else {
        query.to_owned()
    }
}

/// Prefix-filtered command history navigation state (`Up`/`Down`).
#[derive(Clone, Debug, Default)]
pub struct SmartHistoryState {
    prefix: Option<String>,
    matches: Vec<String>,
    index: usize,
}

impl SmartHistoryState {
    pub fn reset(&mut self) {
        self.prefix = None;
        self.matches.clear();
        self.index = 0;
    }

    pub fn is_active(&self) -> bool {
        self.prefix.is_some()
    }

    /// Moves toward older matching entries. Returns `None` if standard history should be used.
    pub fn up(&mut self, current_input: &str, all_entries: &[String]) -> Option<String> {
        if self.prefix.is_none() {
            if current_input.is_empty() {
                return None;
            }
            let lower = current_input.to_lowercase();
            let mut matches: Vec<String> = all_entries
                .iter()
                .filter(|e| e.to_lowercase().starts_with(&lower) && e.as_str() != current_input)
                .cloned()
                .collect();
            if matches.is_empty() {
                return None;
            }
            matches.dedup();
            self.prefix = Some(current_input.to_owned());
            self.index = matches.len() - 1;
            self.matches = matches;
            return Some(self.matches[self.index].clone());
        }

        if self.index > 0 {
            self.index -= 1;
        }
        self.matches.get(self.index).cloned()
    }

    /// Moves toward newer matching entries, restoring the typed prefix at the bottom.
    /// Returns `None` if prefix mode is not active.
    pub fn down(&mut self) -> Option<String> {
        self.prefix.as_ref()?;
        if self.index + 1 < self.matches.len() {
            self.index += 1;
            return self.matches.get(self.index).cloned();
        }
        let saved = self.prefix.take().unwrap_or_default();
        self.matches.clear();
        self.index = 0;
        Some(saved)
    }
}

/// Loads saved local console history lines from `TYPE_SAVE`.
pub fn load_console_history(storage: &Storage) -> Vec<String> {
    let Some(bytes) = storage.read_file_str(CONSOLE_HISTORY_FILENAME, TYPE_SAVE) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_end_matches('\r');
        if !trimmed.is_empty() {
            out.push(trimmed.to_owned());
        }
    }
    if out.len() > MAX_SAVED_CONSOLE_HISTORY {
        let drop_n = out.len() - MAX_SAVED_CONSOLE_HISTORY;
        out.drain(..drop_n);
    }
    out
}

/// Saves local console history lines to `TYPE_SAVE`.
pub fn save_console_history(storage: &Storage, entries: &[String]) {
    let start = entries.len().saturating_sub(MAX_SAVED_CONSOLE_HISTORY);
    let Some((mut file, _)) = storage.open_file(CONSOLE_HISTORY_FILENAME, IOFLAG_WRITE, TYPE_SAVE)
    else {
        return;
    };
    for line in &entries[start..] {
        let sanitized = line.replace(['\r', '\n'], " ");
        if !sanitized.is_empty() {
            let _ = writeln!(file, "{sanitized}");
        }
    }
}

/// Rendered backlog entry bounds for right-click hit testing.
#[derive(Clone, Debug)]
pub struct ConsoleBacklogHit {
    pub y_top: f32,
    pub y_bottom: f32,
    pub text: String,
}

/// State for the vertical completion popup in the console.
#[derive(Clone, Debug, Default)]
pub struct ConsoleCompletionPopupState {
    pub scroll_offset: usize,
    pub popup_rect: Option<UiRect>,
    pub item_rects: Vec<(usize, UiRect)>,
    pub last_chosen: i32,
    pub last_count: usize,
}

impl ConsoleCompletionPopupState {
    pub fn clear_rects(&mut self) {
        self.popup_rect = None;
        self.item_rects.clear();
    }

    pub fn sync(&mut self, total: usize, chosen: i32, max_rows: usize) {
        if total == 0 {
            self.scroll_offset = 0;
            self.last_chosen = -1;
            self.last_count = 0;
            return;
        }
        if total != self.last_count {
            self.scroll_offset = self.scroll_offset.min(total.saturating_sub(max_rows));
            self.last_count = total;
        }
        if chosen >= 0 && chosen != self.last_chosen {
            let c = chosen as usize;
            if c < self.scroll_offset {
                self.scroll_offset = c;
            } else if c >= self.scroll_offset + max_rows {
                self.scroll_offset = c + 1 - max_rows;
            }
        }
        self.last_chosen = chosen;
    }

    pub fn scroll(&mut self, delta_rows: i32, total: usize, max_rows: usize) {
        let max_off = total.saturating_sub(max_rows);
        let next = (self.scroll_offset as i32 + delta_rows).clamp(0, max_off as i32);
        self.scroll_offset = next as usize;
    }

    pub fn hovered_item(&self, pos: Vec2) -> Option<usize> {
        self.item_rects
            .iter()
            .find(|(_, r)| r.inside(pos))
            .map(|(idx, _)| *idx)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleContextAction {
    CopySelection,
    CopyLine,
    InsertCommand,
    SearchText,
}

/// Right-click context menu state for the console backlog.
#[derive(Clone, Debug, Default)]
pub struct ConsoleContextMenuState {
    pub open: bool,
    pub pos: Vec2,
    pub line_text: String,
    pub selected_text: String,
    pub menu_rect: Option<UiRect>,
    pub actions: Vec<(ConsoleContextAction, UiRect)>,
}

impl ConsoleContextMenuState {
    pub fn close(&mut self) {
        self.open = false;
        self.menu_rect = None;
        self.actions.clear();
    }

    pub fn open_at(&mut self, pos: Vec2, line_text: String, selected_text: String) {
        self.open = true;
        self.pos = pos;
        self.line_text = line_text;
        self.selected_text = selected_text;
        self.menu_rect = None;
        self.actions.clear();
    }
}

const COLOR_RESH_KEYWORD: ColorRgba = ColorRgba::new(0.84, 0.56, 0.98, 1.0);
const COLOR_RESH_OPERATOR: ColorRgba = ColorRgba::new(0.65, 0.88, 0.96, 1.0);

fn is_reshell_keyword(word: &str) -> bool {
    matches!(
        word,
        "var"
            | "const"
            | "public"
            | "define"
            | "if"
            | "else"
            | "for"
            | "in"
            | "while"
            | "match"
            | "try"
            | "catch"
            | "return"
            | "break"
            | "continue"
            | "true"
            | "false"
            | "null"
    )
}

/// Highlights a console input line, including ReShell tokens (`$var`, `${...}`, `'...'`, operators, keywords) when enabled.
pub fn highlight_console_input_reshell(
    line: &str,
    lookup: &dyn ConsoleTokenLookup,
    reverse_map: &[(char, char)],
    fix_layout: bool,
    reshell_enabled: bool,
) -> Vec<TextColorSplit> {
    if !reshell_enabled || !super::resh::shell::contains_reshell_syntax(line) {
        return highlight_console_input(line, lookup, reverse_map, fix_layout);
    }
    let bytes = line.as_bytes();
    let mut splits = Vec::new();
    let mut i = 0usize;
    let mut expect_cmd = true;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'\'' {
            let start = i;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            push_split(
                &mut splits,
                start,
                i,
                if closed { COLOR_STRING } else { COLOR_STRING_UNCLOSED },
            );
            expect_cmd = false;
            continue;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            push_split(
                &mut splits,
                start,
                i,
                if closed { COLOR_STRING } else { COLOR_STRING_UNCLOSED },
            );
            expect_cmd = false;
            continue;
        }
        if b == b'$' {
            let start = i;
            i += 1;
            if bytes.get(i) == Some(&b'{') {
                let mut depth = 1i32;
                i += 1;
                while i < bytes.len() && depth > 0 {
                    match bytes[i] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                push_split(&mut splits, start, i, COLOR_VAR_VALID);
            } else if bytes.get(i) == Some(&b'(') {
                let mut depth = 1i32;
                i += 1;
                while i < bytes.len() && depth > 0 {
                    match bytes[i] {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                push_split(&mut splits, start, i, COLOR_CMD_VALID);
            } else {
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.' || matches!(bytes[i], b'?' | b'#' | b'@' | b'*'))
                {
                    i += 1;
                }
                push_split(&mut splits, start, i, COLOR_VAR_VALID);
            }
            expect_cmd = false;
            continue;
        }
        if (b == b'&' && bytes.get(i + 1) == Some(&b'&'))
            || (b == b'|' && bytes.get(i + 1) == Some(&b'|'))
            || (b == b'>' && bytes.get(i + 1) == Some(&b'>'))
            || (b == b'/' && bytes.get(i + 1) == Some(&b'/'))
            || (b == b'*' && bytes.get(i + 1) == Some(&b'*'))
            || (b == b'=' && bytes.get(i + 1) == Some(&b'~'))
            || (b == b'?' && bytes.get(i + 1) == Some(&b'?'))
        {
            push_split(&mut splits, i, i + 2, COLOR_RESH_OPERATOR);
            i += 2;
            expect_cmd = true;
            continue;
        }
        if matches!(b, b'|' | b'>' | b';') {
            push_split(
                &mut splits,
                i,
                i + 1,
                if b == b';' { COLOR_SEMICOLON } else { COLOR_RESH_OPERATOR },
            );
            i += 1;
            expect_cmd = true;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            push_split(&mut splits, start, i, COLOR_NUMBER);
            expect_cmd = false;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' || b == b'+' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let color = if is_reshell_keyword(word) {
                COLOR_RESH_KEYWORD
            } else if super::resh::vm::resolve_builtin(word).is_some() {
                COLOR_CMD_VALID
            } else if expect_cmd {
                match lookup.classify(word) {
                    ConsoleTokenKind::Command => COLOR_CMD_VALID,
                    ConsoleTokenKind::Variable => COLOR_VAR_VALID,
                    ConsoleTokenKind::Unknown => COLOR_CMD_UNKNOWN,
                }
            } else {
                COLOR_DEFAULT_ARG
            };
            push_split(&mut splits, start, i, color);
            expect_cmd = false;
            continue;
        }
        i += 1;
    }

    splits
}

const RESHELL_STATE_ROOTS: &[&str] = &[
    "$self", "$dummy", "$players", "$spec", "$cam", "$server", "$mode", "$tuning", "$vote",
    "$map", "$net", "$client", "$?", "$#", "$@", "$*", "$stroke",
];

fn state_fields_for_root(root: &str) -> &'static [&'static str] {
    match root {
        "self" => &[
            "id", "name", "clan", "country", "skin", "team", "dd_team", "auth_level", "afk",
            "paused", "spec", "alive", "pos", "pos_tile", "vel", "speed", "angle", "aim_dir",
            "direction", "grounded", "on_players", "in_freeze_tile", "tune_zone", "jumps",
            "jumps_used", "jumps_left", "has_double_jump", "endless_jump", "jetpack", "solo",
            "super", "invincible", "collision_disabled", "frozen", "deep_frozen", "live_frozen",
            "freeze_ticks", "freeze_secs", "health", "armor", "ninja_ticks", "weapon",
            "weapon_name", "ammo", "reload_ticks", "weapons", "has_weapon(", "has_telegun_gun",
            "has_telegun_grenade", "has_telegun_laser", "last_unfrozen_weapon", "hook_state",
            "hook_pos", "hook_dir", "hook_ticks_left", "hooked_player", "endless_hook",
            "hook_hit_disabled", "race_active", "race_time", "best_time", "has_flag",
            "switch_state(",
        ],
        "dummy" => &[
            "connected", "active_control", "copying", "hammerfly", "id", "name", "pos",
            "pos_tile", "vel", "speed", "angle", "alive", "frozen", "deep_frozen", "live_frozen",
            "freeze_ticks", "paused", "spec", "grounded", "weapon", "weapon_name", "jumps_left",
            "has_double_jump", "hook_state", "hook_pos", "hooked_player",
        ],
        "players" => &["count", "highest_id", "all", "friends", "foes", "teammates", "by_id(", "by_name("],
        "spec" => &[
            "active", "freeview", "follow", "multiview", "target_id", "target_name", "pos", "zoom",
            "deadzone", "follow_factor", "spectator_count",
        ],
        "cam" => &["pos", "zoom", "mouse_world", "mouse_rel", "screen_w", "screen_h"],
        "server" => &[
            "ip", "name", "gametype", "map", "map_description", "map_best_time", "num_players",
            "team_red_size", "team_blue_size", "score_red", "score_blue", "game_paused",
            "game_over", "tick", "tick_speed", "server_mode",
        ],
        "mode" => &[
            "race", "pvp", "ddrace", "ddnet", "fng", "vanilla", "bw", "fddrace",
            "flag_starts_race", "time_score", "unlimited_ammo", "allow_zoom", "allow_hook_coll",
            "ddrace_team", "min_team_size", "max_team_size", "num_ddrace_teams", "old_laser",
            "no_weak_hook_and_bounce",
        ],
        "tuning" => &[
            "zone", "gravity", "ground_control_speed", "ground_control_accel", "ground_friction",
            "ground_jump_impulse", "air_jump_impulse", "air_control_speed", "air_control_accel",
            "air_friction", "hook_length", "hook_fire_speed", "hook_drag_accel", "hook_drag_speed",
            "hook_duration", "player_collision", "player_hooking", "jetpack_strength", "gun_speed",
            "shotgun_speed", "grenade_speed", "laser_reach", "laser_bounce_num", "player_speed",
            "at(",
        ],
        "vote" => &["active", "description", "command", "time_left", "yes", "no", "pass", "total", "my_vote", "queued"],
        "map" => &["width", "height", "tile(", "front_tile(", "is_solid(", "is_freeze(", "is_death(", "is_tele("],
        "net" => &["state", "ping", "fps", "fps_avg", "fps_min", "fps_max", "jitter", "pred_margin", "recording_demo", "recording_video"],
        "client" => &["lang", "window_active", "chat_open", "console_open", "menu_open", "scoreboard_open", "time_ms", "unix", "dt"],
        _ => &[],
    }
}

/// Suggests ReShell `$state.*` completions for the token under the cursor.
pub fn complete_reshell_suggestions(prefix_token: &str) -> Vec<String> {
    let clean = prefix_token.trim_start_matches(['{', '(']);
    let Some(rest) = clean.strip_prefix('$') else {
        return Vec::new();
    };
    if let Some((root, field_prefix)) = rest.split_once('.') {
        let lower = field_prefix.to_ascii_lowercase();
        state_fields_for_root(root)
            .iter()
            .filter(|f| f.to_ascii_lowercase().starts_with(&lower))
            .map(|f| format!("${root}.{f}"))
            .collect()
    } else {
        let lower = format!("${rest}").to_ascii_lowercase();
        RESHELL_STATE_ROOTS
            .iter()
            .filter(|r| r.to_ascii_lowercase().starts_with(&lower))
            .map(|&r| r.to_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockLookup;

    impl ConsoleTokenLookup for MockLookup {
        fn classify(&self, name: &str) -> ConsoleTokenKind {
            match name.to_ascii_lowercase().as_str() {
                "bind" | "echo" | "toggle" | "+left" => ConsoleTokenKind::Command,
                "cl_nameplates" | "re_console_font_size" => ConsoleTokenKind::Variable,
                _ => ConsoleTokenKind::Unknown,
            }
        }
    }

    #[test]
    fn highlight_input_distinguishes_commands_vars_strings_numbers_and_keys() {
        let line = r#"bind f1 "toggle cl_nameplates 0 1"; re_console_font_size 12 # size"#;
        let splits = highlight_console_input(line, &MockLookup, &[], false);
        assert!(!splits.is_empty());
        for w in splits.windows(2) {
            assert!(w[0].char_index + w[0].length <= w[1].char_index);
        }
        assert_eq!(splits[0].color, COLOR_CMD_VALID); // bind
        assert_eq!(splits[1].color, COLOR_KEY); // f1
        assert_eq!(splits[2].color, COLOR_STRING); // "toggle ..."
        assert_eq!(splits[3].color, COLOR_SEMICOLON); // ;
        assert_eq!(splits[4].color, COLOR_VAR_VALID); // re_console_font_size
        assert_eq!(splits[5].color, COLOR_NUMBER); // 12
        assert_eq!(splits[6].color, COLOR_COMMENT); // # size
    }

    #[test]
    fn merge_color_splits_keeps_sorted_non_overlapping_and_prefers_overlay() {
        let base = vec![
            TextColorSplit::new(0, 6, COLOR_CMD_VALID),
            TextColorSplit::new(6, 6, COLOR_NUMBER),
        ];
        let overlay = vec![TextColorSplit::new(3, 5, COLOR_KEY)];
        let merged = merge_color_splits(&base, &overlay);
        assert_eq!(
            merged,
            vec![
                TextColorSplit::new(0, 3, COLOR_CMD_VALID),
                TextColorSplit::new(3, 5, COLOR_KEY),
                TextColorSplit::new(8, 4, COLOR_NUMBER),
            ]
        );
    }

    #[test]
    fn inline_autocomplete_prefers_history_then_commands() {
        let history = vec![
            "cl_nameplates 1".to_owned(),
            "cl_nameplates_size 50".to_owned(),
        ];
        let cmds = vec!["cl_nameplates".to_owned(), "cl_nameplates_always".to_owned()];
        assert_eq!(
            find_inline_autocomplete("cl_name", true, &history, &cmds, &[], -1),
            Some("plates_size 50".to_owned())
        );
        assert_eq!(
            find_inline_autocomplete("cl_nameplates_a", true, &history, &cmds, &[], -1),
            Some("lways".to_owned())
        );
        assert_eq!(
            find_inline_autocomplete("cl_name", false, &history, &cmds, &[], -1),
            None
        );
        // After ';' command separator, both command and argument inline hints still work.
        assert_eq!(
            find_inline_autocomplete("echo 1; cl_name", true, &history, &cmds, &[], -1),
            Some("plates".to_owned())
        );
        assert_eq!(
            find_inline_autocomplete(
                "echo 1; toggle cl_name",
                true,
                &history,
                &[],
                &cmds,
                15
            ),
            Some("plates".to_owned())
        );
    }

    #[test]
    fn smart_history_filters_by_prefix_and_restores_on_down() {
        let entries = vec![
            "echo one".to_owned(),
            "cl_nameplates 1".to_owned(),
            "echo two".to_owned(),
        ];
        let mut st = SmartHistoryState::default();
        assert_eq!(st.up("ec", &entries), Some("echo two".to_owned()));
        assert_eq!(st.up("ec", &entries), Some("echo one".to_owned()));
        assert_eq!(st.down(), Some("echo two".to_owned()));
        assert_eq!(st.down(), Some("ec".to_owned()));
        assert!(!st.is_active());
    }

    #[test]
    fn fix_console_command_layout_fixes_command_only_not_args() {
        let map = vec![
            ('у', 'e'),
            ('с', 'c'),
            ('р', 'h'),
            ('щ', 'o'),
            ('п', 'g'),
            ('к', 'r'),
            ('ш', 'i'),
            ('м', 'v'),
        ];
        let fixed = fix_console_command_layout("усрщ привет", &MockLookup, &map);
        assert_eq!(fixed, Some("echo привет".to_owned()));
    }
}
