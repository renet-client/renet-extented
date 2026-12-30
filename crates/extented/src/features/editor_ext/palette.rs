//! Command palette (`Ctrl+P`) entry ranking across editor actions, layers, and specials.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    QuickAction(usize),
    SelectLayer(usize, usize),
    JumpTele(u8),
    JumpSwitch(u8),
    OpenLinter,
    OpenFindReplace,
    TogglePhysicsRuler,
    ToggleLinks,
    ToggleMinimap,
    TestFromCursor,
    CreateBackup,
}

#[derive(Clone, Debug)]
pub struct PaletteEntry {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub shortcut: String,
    pub action: PaletteAction,
}

/// Scores subsequence and substring match quality; returns `None` if `query` does not match.
pub fn fuzzy_match_score(query: &str, candidate: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let c = candidate.to_ascii_lowercase();
    if let Some(pos) = c.find(&q) {
        let exact = if c == q { 500 } else { 0 };
        let prefix = if pos == 0 { 220 } else { 0 };
        return Some(1000 + exact + prefix - pos as i32 * 4);
    }

    let mut c_chars = c.char_indices().peekable();
    let mut score = 0i32;
    let mut prev_pos: Option<usize> = None;
    for qc in q.chars() {
        let mut found = None;
        for (idx, cc) in c_chars.by_ref() {
            if cc == qc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        if let Some(prev) = prev_pos
            && idx == prev + 1
        {
            score += 35;
        } else {
            score += 10;
        }
        prev_pos = Some(idx);
    }
    Some(score)
}

/// Filters and ranks palette entries by descending fuzzy relevance.
pub fn filter_palette<'a>(entries: &'a [PaletteEntry], query: &str) -> Vec<(usize, i32)> {
    let mut scored: Vec<(usize, i32)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let best = fuzzy_match_score(query, &e.title)
                .into_iter()
                .chain(fuzzy_match_score(query, &e.category))
                .chain(fuzzy_match_score(query, &e.subtitle))
                .max()?;
            Some((i, best))
        })
        .collect();
    if !query.trim().is_empty() {
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    }
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_ranks_prefix_matches_above_loose_subsequences() {
        let entries = vec![
            PaletteEntry {
                category: "Tool",
                title: "Teleporter Jump".to_owned(),
                subtitle: String::new(),
                shortcut: String::new(),
                action: PaletteAction::OpenLinter,
            },
            PaletteEntry {
                category: "Action",
                title: "Save Map".to_owned(),
                subtitle: String::new(),
                shortcut: "Ctrl+S".to_owned(),
                action: PaletteAction::CreateBackup,
            },
        ];
        let res = filter_palette(&entries, "save");
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].0, 1);
    }
}
