//! Word-list chat filter reading comma-separated banned words from `renet_bannedwords.txt` in `TYPE_SAVE`.

use std::collections::HashSet;

use renet_engine::storage::{Storage, TYPE_SAVE};

pub const CHAT_FILTER_FILENAME: &str = "renet_bannedwords.txt";
pub const CHAT_FILTER_CHAR_ASTERISK: i32 = 0;
pub const CHAT_FILTER_CHAR_HASH: i32 = 1;

/// Returns the replacement character configured by `re_chat_filter_char`.
pub fn chat_filter_replacement_char(mode: i32) -> char {
    if mode == CHAT_FILTER_CHAR_HASH {
        '#'
    } else {
        '*'
    }
}

/// Parses comma/newline-separated banned words, trimmed and sorted longest-first.
pub fn parse_banned_words(raw: &str) -> Vec<Vec<char>> {
    let mut seen = HashSet::new();
    let mut out: Vec<Vec<char>> = Vec::new();
    for part in raw.split([',', '\n', '\r']) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower: Vec<char> = trimmed
            .chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
            .collect();
        if seen.insert(lower.clone()) {
            out.push(lower);
        }
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.len()));
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Replaces matching words character-by-character with `replacement`.
pub fn filter_banned_words(
    input: &str,
    words: &[Vec<char>],
    replacement: char,
    whole_words: bool,
) -> String {
    if input.is_empty() || words.is_empty() {
        return input.to_owned();
    }
    let chars: Vec<char> = input.chars().collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut mask = vec![false; chars.len()];

    for word in words {
        let wlen = word.len();
        if wlen == 0 || wlen > chars.len() {
            continue;
        }
        for i in 0..=chars.len() - wlen {
            if lower[i..i + wlen] != word[..] {
                continue;
            }
            if whole_words {
                let before_ok = i == 0 || !is_word_char(chars[i - 1]);
                let after_ok = i + wlen == chars.len() || !is_word_char(chars[i + wlen]);
                if !before_ok || !after_ok {
                    continue;
                }
            }
            mask[i..i + wlen].fill(true);
        }
    }

    let mut out = String::with_capacity(input.len());
    for (idx, &ch) in chars.iter().enumerate() {
        out.push(if mask[idx] { replacement } else { ch });
    }
    out
}

/// Loaded banned-word list from the user save directory (`TYPE_SAVE`).
#[derive(Clone, Debug, Default)]
pub struct ChatFilterState {
    words: Vec<Vec<char>>,
    file_found: bool,
}

impl ChatFilterState {
    /// Reloads `renet_bannedwords.txt` strictly from `TYPE_SAVE`.
    pub fn reload(&mut self, storage: &Storage) {
        self.file_found = storage.file_exists(CHAT_FILTER_FILENAME, TYPE_SAVE);
        let Some(bytes) = storage.read_file_str(CHAT_FILTER_FILENAME, TYPE_SAVE) else {
            self.words.clear();
            return;
        };
        let text = String::from_utf8_lossy(&bytes);
        self.words = parse_banned_words(&text);
    }

    /// Parses comma/newline-separated banned words directly from an in-memory string.
    pub fn reload_from_str(&mut self, raw: &str) {
        self.file_found = true;
        self.words = parse_banned_words(raw);
    }

    /// Reloads banned words using the platform source (config string on Android, file otherwise).
    pub fn reload_for_platform(&mut self, storage: &Storage, words: &str) {
        if cfg!(target_os = "android") {
            self.reload_from_str(words);
        } else {
            self.reload(storage);
        }
    }

    pub fn status(&self) -> (bool, usize) {
        (self.file_found, self.words.len())
    }

    pub fn filter_text(&self, input: &str, char_mode: i32, whole_words: bool) -> String {
        filter_banned_words(
            input,
            &self.words,
            chat_filter_replacement_char(char_mode),
            whole_words,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_from_str_updates_and_clears_words() {
        let mut state = ChatFilterState::default();
        state.reload_from_str("badword, spam");
        assert_eq!(state.status(), (true, 2));
        assert_eq!(state.filter_text("BadWord here", 0, true), "******* here");

        state.reload_from_str("");
        assert_eq!(state.status(), (true, 0));
        assert_eq!(state.filter_text("BadWord here", 0, true), "BadWord here");
    }

    #[test]
    fn parse_banned_words_splits_commas_and_newlines() {
        let words = parse_banned_words(" foo, Bar ,\nBAZ, ,foo,\r\nПлохоеСлово ");
        assert_eq!(words.len(), 4);
        assert_eq!(words[0].iter().collect::<String>(), "плохоеслово");
    }

    #[test]
    fn filter_banned_words_respects_whole_words_and_unicode_lengths() {
        let words = parse_banned_words("bad, слово");
        assert_eq!(
            filter_banned_words("Bad badge Слово!", &words, '*', true),
            "*** badge *****!"
        );
        assert_eq!(
            filter_banned_words("Bad badge Слово!", &words, '#', false),
            "### ###ge #####!"
        );
    }
}
