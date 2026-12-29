//! Inline shell detection, `&&`/`||` chains, stream filters (`|`), and sandboxed redirections (`>`, `>>`).

use super::types::regex_is_match;
use super::value::ReshError;

/// Returns `true` when an F1 console / bind line uses ReShell syntax rather than classic DDNet commands.
pub fn contains_reshell_syntax(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with("mc;") {
        return false;
    }
    if matches_keyword_prefix(trimmed) {
        return true;
    }

    let bytes = trimmed.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if b == b'\\' && in_double {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if b == b'\'' && !in_double {
            return true;
        }
        if b == b'$' {
            if bytes.get(i + 1).is_some_and(|&n| {
                n == b'{' || n == b'(' || n.is_ascii_alphabetic() || n == b'_' || matches!(n, b'?' | b'#' | b'@' | b'*' | b'0'..=b'9')
            }) {
                return true;
            }
        }
        if !in_double {
            if (b == b'&' && bytes.get(i + 1) == Some(&b'&'))
                || (b == b'|' && bytes.get(i + 1) == Some(&b'|'))
                || b == b'|'
                || b == b'>'
            {
                return true;
            }
            if b == b'#' {
                // DDNet comments outside quotes end the line; stop scanning
                break;
            }
        }
        i += 1;
    }
    false
}

fn matches_keyword_prefix(s: &str) -> bool {
    for kw in [
        "var ", "const ", "public ", "define ", "if ", "if(", "while ", "while(", "for ",
        "for(", "match ", "match(", "try ", "try{", "{",
    ] {
        if s.starts_with(kw) {
            return true;
        }
    }
    false
}

/// Checks if a single statement looks like a C-style script statement rather than a shell pipeline.
pub fn is_script_statement_line(line: &str) -> bool {
    let s = line.trim();
    if matches_keyword_prefix(s) {
        return true;
    }
    if s.starts_with('$')
        && let Some(eq_pos) = find_top_level_assign(s)
        && eq_pos > 0
    {
        return true;
    }
    false
}

fn find_top_level_assign(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut in_quote: Option<u8> = None;
    for i in 0..bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' {
                continue;
            }
            if b == q {
                in_quote = None;
            }
            continue;
        }
        if matches!(b, b'\'' | b'"' | b'`') {
            in_quote = Some(b);
            continue;
        }
        if b == b'=' && bytes.get(i + 1) != Some(&b'=') && bytes.get(i + 1) != Some(&b'>') && bytes.get(i + 1) != Some(&b'~') {
            return Some(i);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainLink {
    Start,
    And,
    Or,
    Seq,
}

#[derive(Clone, Debug)]
pub struct ShellRedirect {
    pub path: String,
    pub append: bool,
}

#[derive(Clone, Debug)]
pub struct ShellPipeline {
    pub link: ChainLink,
    pub command: String,
    pub filters: Vec<String>,
    pub redirect: Option<ShellRedirect>,
}

/// Splits a shell line into `&&` / `||` / `;` chained pipelines with `|` filters and `>` / `>>` redirects.
pub fn parse_shell_chains(line: &str) -> Result<Vec<ShellPipeline>, ReshError> {
    let segments = split_top_level_chains(line)?;
    let mut out = Vec::with_capacity(segments.len());
    for (link, seg) in segments {
        let (pipeline_str, redirect) = extract_redirect(&seg)?;
        let parts = split_top_level_pipes(&pipeline_str)?;
        if parts.is_empty() || parts[0].trim().is_empty() {
            continue;
        }
        let command = parts[0].trim().to_owned();
        let filters = parts[1..].iter().map(|p| p.trim().to_owned()).collect();
        out.push(ShellPipeline {
            link,
            command,
            filters,
            redirect,
        });
    }
    Ok(out)
}

fn split_top_level_chains(line: &str) -> Result<Vec<(ChainLink, String)>, ReshError> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut cur_link = ChainLink::Start;
    let mut start = 0usize;
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;
    let mut paren = 0i32;
    let mut brace = 0i32;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' && q != b'\'' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => in_quote = Some(b),
            b'(' => paren += 1,
            b')' if paren > 0 => paren -= 1,
            b'{' => brace += 1,
            b'}' if brace > 0 => brace -= 1,
            b';' if paren == 0 && brace == 0 => {
                out.push((cur_link, line[start..i].trim().to_owned()));
                cur_link = ChainLink::Seq;
                start = i + 1;
            }
            b'&' if paren == 0 && brace == 0 && bytes.get(i + 1) == Some(&b'&') => {
                out.push((cur_link, line[start..i].trim().to_owned()));
                cur_link = ChainLink::And;
                i += 2;
                start = i;
                continue;
            }
            b'|' if paren == 0 && brace == 0 && bytes.get(i + 1) == Some(&b'|') => {
                out.push((cur_link, line[start..i].trim().to_owned()));
                cur_link = ChainLink::Or;
                i += 2;
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = line[start..].trim();
    if !tail.is_empty() {
        out.push((cur_link, tail.to_owned()));
    }
    Ok(out)
}

fn split_top_level_pipes(seg: &str) -> Result<Vec<String>, ReshError> {
    let bytes = seg.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;
    let mut paren = 0i32;
    let mut brace = 0i32;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' && q != b'\'' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => in_quote = Some(b),
            b'(' => paren += 1,
            b')' if paren > 0 => paren -= 1,
            b'{' => brace += 1,
            b'}' if brace > 0 => brace -= 1,
            b'|' if paren == 0 && brace == 0 && bytes.get(i + 1) != Some(&b'|') => {
                out.push(seg[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(seg[start..].trim().to_owned());
    Ok(out)
}

fn extract_redirect(seg: &str) -> Result<(String, Option<ShellRedirect>), ReshError> {
    let bytes = seg.as_bytes();
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;
    let mut paren = 0i32;
    let mut brace = 0i32;
    let mut redir_pos = None;
    let mut append = false;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' && q != b'\'' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => in_quote = Some(b),
            b'(' => paren += 1,
            b')' if paren > 0 => paren -= 1,
            b'{' => brace += 1,
            b'}' if brace > 0 => brace -= 1,
            b'>' if paren == 0 && brace == 0 => {
                append = bytes.get(i + 1) == Some(&b'>');
                redir_pos = Some(i);
                break;
            }
            _ => {}
        }
        i += 1;
    }

    let Some(pos) = redir_pos else {
        return Ok((seg.to_owned(), None));
    };
    let path_raw = seg[pos + if append { 2 } else { 1 }..].trim();
    if path_raw.is_empty() {
        return Err(ReshError::new("shell redirect missing output file path"));
    }
    let path = unquote_token(path_raw);
    Ok((
        seg[..pos].trim().to_owned(),
        Some(ShellRedirect { path, append }),
    ))
}

fn unquote_token(tok: &str) -> String {
    let t = tok.trim();
    if ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
        && t.len() >= 2
    {
        return t[1..t.len() - 1].to_owned();
    }
    t.to_owned()
}

/// Applies built-in stream filters (`grep`, `sed`/`replace`, `cut`, `sort`, `uniq`, `head`, `tail`, `count`).
pub fn apply_stream_filter(lines: Vec<String>, filter_cmd: &str) -> Result<Vec<String>, ReshError> {
    let args = split_shell_words(filter_cmd);
    let Some(name) = args.first().map(String::as_str) else {
        return Ok(lines);
    };
    match name {
        "grep" => {
            let mut invert = false;
            let mut ignore_case = false;
            let mut pat = None;
            for a in &args[1..] {
                match a.as_str() {
                    "-v" => invert = true,
                    "-i" => ignore_case = true,
                    _ if pat.is_none() => pat = Some(a.clone()),
                    _ => {}
                }
            }
            let pat = pat.ok_or_else(|| ReshError::new("grep: missing pattern"))?;
            let mut out = Vec::new();
            for line in lines {
                let matched = if ignore_case {
                    regex_is_match(&line.to_lowercase(), &pat.to_lowercase())
                } else {
                    regex_is_match(&line, &pat)
                }?;
                if matched ^ invert {
                    out.push(line);
                }
            }
            Ok(out)
        }
        "replace" | "sed" => {
            let (from, to) = if name == "sed" && args.len() >= 2 {
                parse_sed_expr(&args[1])?
            } else if args.len() >= 3 {
                (args[1].clone(), args[2].clone())
            } else {
                return Err(ReshError::new("replace/sed: expected pattern and replacement"));
            };
            Ok(lines.into_iter().map(|l| l.replace(&from, &to)).collect())
        }
        "cut" => {
            let mut delim = " ".to_owned();
            let mut field_idx = 0usize;
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "-d" && i + 1 < args.len() {
                    delim = args[i + 1].clone();
                    i += 2;
                } else if args[i] == "-f" && i + 1 < args.len() {
                    field_idx = args[i + 1]
                        .parse::<usize>()
                        .unwrap_or(1)
                        .saturating_sub(1);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            Ok(lines
                .into_iter()
                .map(|l| l.split(&delim).nth(field_idx).unwrap_or("").to_owned())
                .collect())
        }
        "sort" => {
            let rev = args.iter().any(|a| a == "-r");
            let mut out = lines;
            out.sort();
            if rev {
                out.reverse();
            }
            Ok(out)
        }
        "uniq" => {
            let mut out: Vec<String> = Vec::new();
            for l in lines {
                if out.last().is_none_or(|prev| prev != &l) {
                    out.push(l);
                }
            }
            Ok(out)
        }
        "head" => {
            let n = parse_count_arg(&args[1..], 10);
            Ok(lines.into_iter().take(n).collect())
        }
        "tail" => {
            let n = parse_count_arg(&args[1..], 10);
            let skip = lines.len().saturating_sub(n);
            Ok(lines.into_iter().skip(skip).collect())
        }
        "count" | "wc" => Ok(vec![lines.len().to_string()]),
        _ => Err(ReshError::new(format!("unknown pipeline filter '{name}'"))),
    }
}

fn parse_sed_expr(expr: &str) -> Result<(String, String), ReshError> {
    if let Some(rest) = expr.strip_prefix("s")
        && let Some(delim) = rest.chars().next()
    {
        let parts: Vec<&str> = rest[delim.len_utf8()..].split(delim).collect();
        if parts.len() >= 2 {
            return Ok((parts[0].to_owned(), parts[1].to_owned()));
        }
    }
    Err(ReshError::new("sed: expected s/from/to/"))
}

fn parse_count_arg(args: &[String], default: usize) -> usize {
    for a in args {
        let stripped = a.strip_prefix('-').unwrap_or(a);
        if let Ok(n) = stripped.parse::<usize>() {
            return n;
        }
    }
    default
}

/// Splits a shell command into tokens, preserving `'...'` and `"..."` quotes.
pub fn split_shell_words(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote: Option<char> = None;
    let mut has_token = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if let Some(q) = in_quote {
            if c == '\\' && q == '"' && let Some(&next) = chars.peek() {
                cur.push(next);
                chars.next();
                continue;
            }
            if c == q {
                in_quote = None;
            } else {
                cur.push(c);
            }
            continue;
        }
        if c == '\'' || c == '"' {
            in_quote = Some(c);
            has_token = true;
            continue;
        }
        if c.is_whitespace() {
            if has_token {
                out.push(std::mem::take(&mut cur));
                has_token = false;
            }
            continue;
        }
        cur.push(c);
        has_token = true;
    }
    if has_token {
        out.push(cur);
    }
    out
}

/// Splits a command string into raw pieces respecting quotes so `'...'` is kept literal during interpolation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellChunk {
    RawSingleQuoted(String),
    UnquotedOrDouble(String),
}

pub fn split_raw_vs_interp_chunks(cmd: &str) -> Vec<ShellChunk> {
    let mut chunks = Vec::new();
    let mut buf = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;

    for ch in cmd.chars() {
        if escaped {
            buf.push(ch);
            escaped = false;
            continue;
        }
        if in_single {
            if ch == '\'' {
                chunks.push(ShellChunk::RawSingleQuoted(std::mem::take(&mut buf)));
                in_single = false;
            } else {
                buf.push(ch);
            }
            continue;
        }
        if ch == '\\' && in_double {
            buf.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_double = !in_double;
            buf.push(ch);
            continue;
        }
        if ch == '\'' && !in_double {
            if !buf.is_empty() {
                chunks.push(ShellChunk::UnquotedOrDouble(std::mem::take(&mut buf)));
            }
            in_single = true;
            continue;
        }
        buf.push(ch);
    }
    if !buf.is_empty() {
        if in_single {
            chunks.push(ShellChunk::RawSingleQuoted(buf));
        } else {
            chunks.push(ShellChunk::UnquotedOrDouble(buf));
        }
    }
    chunks
}
