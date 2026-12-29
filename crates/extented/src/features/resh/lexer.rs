//! Lexer for ReShell scripts and inline expressions.

use super::value::ReshError;

#[derive(Clone, Debug, PartialEq)]
pub enum InterpPart {
    Literal(String),
    Var(String),
    Expr { src: String, fmt: Option<String> },
    CmdCapture(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    // Literals and identifiers
    Int(i64),
    Float(f64),
    RawString(String),
    InterpString(Vec<InterpPart>),
    Ident(String),
    DollarVar(String),
    Bool(bool),
    Null,

    // Keywords
    Var,
    Const,
    Public,
    Define,
    If,
    Else,
    For,
    In,
    While,
    Match,
    Try,
    Catch,
    Return,
    Break,
    Continue,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    Pow,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    FloorDivAssign,
    PercentAssign,
    PowAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
    UShrAssign,
    PlusPlus,
    MinusMinus,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    RegexMatch,
    AndAnd,
    OrOr,
    Bang,
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    Shr,
    UShr,
    Question,
    Colon,
    NullCoalesce,
    FatArrow,
    DotDot,
    DotDotEq,
    DotDotDot,
    Dot,
    Comma,
    Semi,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    MapStart,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub line: u32,
    pub col: u32,
    pub start: usize,
    pub end: usize,
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, ReshError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut col = 1u32;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            if b == b'\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
            i += 1;
            continue;
        }

        // Line comments: `# ...` (not `#{`)
        if b == b'#' && bytes.get(i + 1) != Some(&b'{') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
                col += 1;
            }
            continue;
        }
        // `//` is floor division in expressions, EXCEPT `///` or `//` followed by comment? Wait:
        // In C-like ReShell `//` is both comment in concept examples (line 42, 108, 226) AND floor-div!
        // Disambiguation rule: `//` after a value-ending token (Int, Float, Ident, DollarVar, RParen, RBracket, Bool, RawString, InterpString)
        // is FloorDiv; at statement start or after operators/semicolon/comma/opening delimiters it is a line comment!
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let prev_is_value = tokens.last().is_some_and(|t: &Token| {
                matches!(
                    t.kind,
                    TokenKind::Int(_)
                        | TokenKind::Float(_)
                        | TokenKind::Ident(_)
                        | TokenKind::DollarVar(_)
                        | TokenKind::RParen
                        | TokenKind::RBracket
                        | TokenKind::Bool(_)
                        | TokenKind::RawString(_)
                        | TokenKind::InterpString(_)
                )
            });
            if !prev_is_value && bytes.get(i + 2) != Some(&b'=') {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                    col += 1;
                }
                continue;
            }
        }

        // Block comments `/* ... */`
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start_line = line;
            let start_col = col;
            i += 2;
            col += 2;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    i += 2;
                    col += 2;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
                i += 1;
            }
            if !closed {
                return Err(ReshError::at("unclosed block comment", start_line, start_col));
            }
            continue;
        }

        let start = i;
        let tok_line = line;
        let tok_col = col;

        let kind = match b {
            b'\'' => {
                let text = read_raw_string(src, &mut i, &mut line, &mut col)?;
                TokenKind::RawString(text)
            }
            b'"' | b'`' => {
                let parts = read_interp_string(src, b, &mut i, &mut line, &mut col)?;
                TokenKind::InterpString(parts)
            }
            b'$' => read_dollar_var(src, &mut i, &mut col)?,
            b'0'..=b'9' => read_number(src, &mut i, &mut col, tok_line, tok_col)?,
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => read_ident_or_kw(src, &mut i, &mut col),
            b'#' => {
                if bytes.get(i + 1) == Some(&b'{') {
                    i += 2;
                    col += 2;
                    TokenKind::MapStart
                } else {
                    return Err(ReshError::at("unexpected '#'", tok_line, tok_col));
                }
            }
            _ => read_punct(bytes, &mut i, &mut col, tok_line, tok_col)?,
        };

        tokens.push(Token {
            kind,
            line: tok_line,
            col: tok_col,
            start,
            end: i,
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        col,
        start: i,
        end: i,
    });
    Ok(tokens)
}

fn read_raw_string(
    src: &str,
    i: &mut usize,
    line: &mut u32,
    col: &mut u32,
) -> Result<String, ReshError> {
    let start_line = *line;
    let start_col = *col;
    let bytes = src.as_bytes();
    *i += 1;
    *col += 1;
    let mut out = String::new();
    while *i < bytes.len() {
        let ch = src[*i..].chars().next().unwrap();
        if ch == '\'' {
            *i += 1;
            *col += 1;
            return Ok(out);
        }
        if ch == '\\' && bytes.get(*i + 1).is_some_and(|&n| n == b'\'' || n == b'\\') {
            out.push(bytes[*i + 1] as char);
            *i += 2;
            *col += 2;
            continue;
        }
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        out.push(ch);
        *i += ch.len_utf8();
    }
    Err(ReshError::at("unclosed single-quoted string", start_line, start_col))
}

/// Tokenizes an unquoted template string supporting `$var`, `${expr[:fmt]}`, and `$(cmd)`.
pub fn tokenize_interp_template(src: &str) -> Result<Vec<InterpPart>, ReshError> {
    let mut i = 0usize;
    let mut line = 1u32;
    let mut col = 1u32;
    read_interp_body(src, None, &mut i, &mut line, &mut col)
}

fn read_interp_string(
    src: &str,
    quote: u8,
    i: &mut usize,
    line: &mut u32,
    col: &mut u32,
) -> Result<Vec<InterpPart>, ReshError> {
    *i += 1;
    *col += 1;
    read_interp_body(src, Some(quote), i, line, col)
}

fn read_interp_body(
    src: &str,
    quote: Option<u8>,
    i: &mut usize,
    line: &mut u32,
    col: &mut u32,
) -> Result<Vec<InterpPart>, ReshError> {
    let start_line = *line;
    let start_col = *col;
    let bytes = src.as_bytes();
    let mut parts = Vec::new();
    let mut buf = String::new();

    while *i < bytes.len() {
        let b = bytes[*i];
        if Some(b) == quote {
            *i += 1;
            *col += 1;
            if !buf.is_empty() || parts.is_empty() {
                parts.push(InterpPart::Literal(buf));
            }
            return Ok(parts);
        }
        if b == b'\n' && quote == Some(b'"') {
            return Err(ReshError::at("unterminated string literal", start_line, start_col));
        }
        if b == b'\\' {
            *i += 1;
            *col += 1;
            let Some(&esc) = bytes.get(*i) else {
                if quote.is_none() {
                    buf.push('\\');
                    break;
                }
                return Err(ReshError::at("unterminated string escape", *line, *col));
            };
            match esc {
                b'n' => buf.push('\n'),
                b'r' => buf.push('\r'),
                b't' => buf.push('\t'),
                b'\\' => buf.push('\\'),
                b'"' => buf.push('"'),
                b'`' => buf.push('`'),
                b'$' => buf.push('$'),
                other => {
                    buf.push('\\');
                    buf.push(other as char);
                }
            }
            *i += 1;
            *col += 1;
            continue;
        }
        if b == b'$' {
            if !buf.is_empty() {
                parts.push(InterpPart::Literal(std::mem::take(&mut buf)));
            }
            if bytes.get(*i + 1) == Some(&b'{') {
                *i += 2;
                *col += 2;
                let inner = read_balanced_braces(src, i, line, col)?;
                let (expr_src, fmt) = split_interp_format(&inner);
                parts.push(InterpPart::Expr { src: expr_src, fmt });
                continue;
            }
            if bytes.get(*i + 1) == Some(&b'(') {
                *i += 2;
                *col += 2;
                let cmd = read_balanced_parens(src, i, line, col)?;
                parts.push(InterpPart::CmdCapture(cmd));
                continue;
            }
            if let Some(var_expr) = try_read_interp_var_path(src, i, col) {
                parts.push(InterpPart::Expr {
                    src: var_expr,
                    fmt: None,
                });
                continue;
            }
            buf.push('$');
            *i += 1;
            *col += 1;
            continue;
        }

        let ch = src[*i..].chars().next().unwrap();
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        buf.push(ch);
        *i += ch.len_utf8();
    }

    if quote.is_some() {
        return Err(ReshError::at("unterminated string literal", start_line, start_col));
    }
    if !buf.is_empty() || parts.is_empty() {
        parts.push(InterpPart::Literal(buf));
    }
    Ok(parts)
}

fn try_read_interp_var_path(src: &str, i: &mut usize, col: &mut u32) -> Option<String> {
    let bytes = src.as_bytes();
    let next = *bytes.get(*i + 1)?;
    if matches!(next, b'#' | b'@' | b'*' | b'?') {
        let out = format!("${}", next as char);
        *i += 2;
        *col += 2;
        return Some(out);
    }
    if next.is_ascii_digit() {
        let start = *i;
        *i += 2;
        *col += 2;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() {
            *i += 1;
            *col += 1;
        }
        return Some(src[start..*i].to_owned());
    }
    if !(next.is_ascii_alphabetic() || next == b'_') {
        return None;
    }
    let start = *i;
    *i += 2;
    *col += 2;
    while *i < bytes.len() && (bytes[*i].is_ascii_alphanumeric() || bytes[*i] == b'_') {
        *i += 1;
        *col += 1;
    }
    // Consume `.field` chains like `$self.pos.x`
    while *i + 1 < bytes.len()
        && bytes[*i] == b'.'
        && (bytes[*i + 1].is_ascii_alphabetic() || bytes[*i + 1] == b'_')
    {
        *i += 1;
        *col += 1;
        while *i < bytes.len() && (bytes[*i].is_ascii_alphanumeric() || bytes[*i] == b'_') {
            *i += 1;
            *col += 1;
        }
    }
    Some(src[start..*i].to_owned())
}

fn read_balanced_braces(
    src: &str,
    i: &mut usize,
    line: &mut u32,
    col: &mut u32,
) -> Result<String, ReshError> {
    let start = *i;
    let start_line = *line;
    let start_col = *col;
    let bytes = src.as_bytes();
    let mut depth = 1usize;
    let mut in_quote: Option<u8> = None;

    while *i < bytes.len() {
        let b = bytes[*i];
        if let Some(q) = in_quote {
            if b == b'\\' && *i + 1 < bytes.len() {
                *i += 2;
                *col += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
        } else {
            match b {
                b'\'' | b'"' | b'`' => in_quote = Some(b),
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        let slice = src[start..*i].to_owned();
                        *i += 1;
                        *col += 1;
                        return Ok(slice);
                    }
                }
                _ => {}
            }
        }
        let ch = src[*i..].chars().next().unwrap();
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += ch.len_utf8();
    }
    Err(ReshError::at("unclosed '${...}' interpolation", start_line, start_col))
}

fn read_balanced_parens(
    src: &str,
    i: &mut usize,
    line: &mut u32,
    col: &mut u32,
) -> Result<String, ReshError> {
    let start = *i;
    let start_line = *line;
    let start_col = *col;
    let bytes = src.as_bytes();
    let mut depth = 1usize;
    let mut in_quote: Option<u8> = None;

    while *i < bytes.len() {
        let b = bytes[*i];
        if let Some(q) = in_quote {
            if b == b'\\' && *i + 1 < bytes.len() {
                *i += 2;
                *col += 2;
                continue;
            }
            if b == q {
                in_quote = None;
            }
        } else {
            match b {
                b'\'' | b'"' | b'`' => in_quote = Some(b),
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        let slice = src[start..*i].to_owned();
                        *i += 1;
                        *col += 1;
                        return Ok(slice);
                    }
                }
                _ => {}
            }
        }
        let ch = src[*i..].chars().next().unwrap();
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += ch.len_utf8();
    }
    Err(ReshError::at("unclosed '$(...)' command substitution", start_line, start_col))
}

/// Splits `${expr:fmt}` without clobbering ternary `cond ? a : b`.
pub fn split_interp_format(inner: &str) -> (String, Option<String>) {
    let bytes = inner.as_bytes();
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut ternary = 0i32;
    let mut in_quote: Option<u8> = None;
    let mut last_colon = None;

    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == b'\\' && i + 1 < bytes.len() {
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
            b')' => paren -= 1,
            b'[' => bracket += 1,
            b']' => bracket -= 1,
            b'{' => brace += 1,
            b'}' => brace -= 1,
            b'?' if paren == 0 && bracket == 0 && brace == 0 => ternary += 1,
            b':' if paren == 0 && bracket == 0 && brace == 0 => {
                if ternary > 0 {
                    ternary -= 1;
                } else {
                    last_colon = Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }

    if let Some(pos) = last_colon {
        let spec = inner[pos + 1..].trim();
        if is_valid_format_spec(spec) {
            return (inner[..pos].trim().to_owned(), Some(spec.to_owned()));
        }
    }
    (inner.to_owned(), None)
}

fn is_valid_format_spec(spec: &str) -> bool {
    if spec.is_empty() {
        return false;
    }
    if let Some(rest) = spec.strip_prefix('.')
        && let Some(d) = rest.strip_suffix('f')
    {
        return !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    }
    let body = spec.strip_prefix('#').unwrap_or(spec);
    let Some(last) = body.chars().last() else {
        return false;
    };
    if !matches!(last, 'b' | 'o' | 'x' | 'X' | 'd') {
        return false;
    }
    let prefix = &body[..body.len() - last.len_utf8()];
    prefix.bytes().all(|b| b.is_ascii_digit())
}

fn read_dollar_var(src: &str, i: &mut usize, col: &mut u32) -> Result<TokenKind, ReshError> {
    let bytes = src.as_bytes();
    *i += 1;
    *col += 1;
    let Some(&b) = bytes.get(*i) else {
        return Err(ReshError::new("unexpected '$' at end of input"));
    };
    if matches!(b, b'#' | b'@' | b'*' | b'?') {
        *i += 1;
        *col += 1;
        return Ok(TokenKind::DollarVar((b as char).to_string()));
    }
    if b.is_ascii_digit() {
        let start = *i;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() {
            *i += 1;
            *col += 1;
        }
        return Ok(TokenKind::DollarVar(src[start..*i].to_owned()));
    }
    if b.is_ascii_alphabetic() || b == b'_' {
        let start = *i;
        while *i < bytes.len() && (bytes[*i].is_ascii_alphanumeric() || bytes[*i] == b'_') {
            *i += 1;
            *col += 1;
        }
        return Ok(TokenKind::DollarVar(src[start..*i].to_owned()));
    }
    Err(ReshError::new("invalid '$' variable name"))
}

fn read_number(
    src: &str,
    i: &mut usize,
    col: &mut u32,
    line: u32,
    start_col: u32,
) -> Result<TokenKind, ReshError> {
    let bytes = src.as_bytes();
    let start = *i;
    if bytes[*i] == b'0' && *i + 1 < bytes.len() {
        let prefix = bytes[*i + 1];
        let radix = match prefix {
            b'x' | b'X' => Some(16),
            b'b' | b'B' => Some(2),
            b'o' | b'O' => Some(8),
            _ => None,
        };
        if let Some(r) = radix {
            *i += 2;
            *col += 2;
            let digits_start = *i;
            while *i < bytes.len()
                && (bytes[*i] == b'_' || (bytes[*i] as char).is_digit(r))
            {
                *i += 1;
                *col += 1;
            }
            let clean: String = src[digits_start..*i]
                .chars()
                .filter(|&c| c != '_')
                .collect();
            if clean.is_empty() {
                return Err(ReshError::at("empty base literal", line, start_col));
            }
            let val = u64::from_str_radix(&clean, r)
                .map_err(|_| ReshError::at("integer literal overflow", line, start_col))?;
            let signed = i64::try_from(val)
                .unwrap_or_else(|_| val as i64);
            return Ok(TokenKind::Int(signed));
        }
    }

    let mut is_float = false;
    while *i < bytes.len() && (bytes[*i].is_ascii_digit() || bytes[*i] == b'_') {
        *i += 1;
        *col += 1;
    }
    if *i + 1 < bytes.len() && bytes[*i] == b'.' && bytes[*i + 1].is_ascii_digit() {
        is_float = true;
        *i += 1;
        *col += 1;
        while *i < bytes.len() && (bytes[*i].is_ascii_digit() || bytes[*i] == b'_') {
            *i += 1;
            *col += 1;
        }
    }
    if *i < bytes.len() && matches!(bytes[*i], b'e' | b'E') {
        is_float = true;
        *i += 1;
        *col += 1;
        if *i < bytes.len() && matches!(bytes[*i], b'+' | b'-') {
            *i += 1;
            *col += 1;
        }
        let exp_start = *i;
        while *i < bytes.len() && (bytes[*i].is_ascii_digit() || bytes[*i] == b'_') {
            *i += 1;
            *col += 1;
        }
        if *i == exp_start {
            return Err(ReshError::at("invalid float exponent", line, start_col));
        }
    }

    let clean: String = src[start..*i].chars().filter(|&c| c != '_').collect();
    if is_float {
        let f = clean
            .parse::<f64>()
            .map_err(|_| ReshError::at("invalid float literal", line, start_col))?;
        Ok(TokenKind::Float(f))
    } else {
        let n = clean
            .parse::<i64>()
            .map_err(|_| ReshError::at("integer literal overflow", line, start_col))?;
        Ok(TokenKind::Int(n))
    }
}

fn read_ident_or_kw(src: &str, i: &mut usize, col: &mut u32) -> TokenKind {
    let bytes = src.as_bytes();
    let start = *i;
    while *i < bytes.len() && (bytes[*i].is_ascii_alphanumeric() || bytes[*i] == b'_') {
        *i += 1;
        *col += 1;
    }
    match &src[start..*i] {
        "var" => TokenKind::Var,
        "const" => TokenKind::Const,
        "public" => TokenKind::Public,
        "define" => TokenKind::Define,
        "if" => TokenKind::If,
        "else" => TokenKind::Else,
        "for" => TokenKind::For,
        "in" => TokenKind::In,
        "while" => TokenKind::While,
        "match" => TokenKind::Match,
        "try" => TokenKind::Try,
        "catch" => TokenKind::Catch,
        "return" => TokenKind::Return,
        "break" => TokenKind::Break,
        "continue" => TokenKind::Continue,
        "true" => TokenKind::Bool(true),
        "false" => TokenKind::Bool(false),
        "null" => TokenKind::Null,
        ident => TokenKind::Ident(ident.to_owned()),
    }
}

fn read_punct(
    bytes: &[u8],
    i: &mut usize,
    col: &mut u32,
    line: u32,
    start_col: u32,
) -> Result<TokenKind, ReshError> {
    let b = bytes[*i];
    let n1 = bytes.get(*i + 1).copied().unwrap_or(0);
    let n2 = bytes.get(*i + 2).copied().unwrap_or(0);
    let n3 = bytes.get(*i + 3).copied().unwrap_or(0);

    let (kind, len) = match (b, n1, n2, n3) {
        (b'>', b'>', b'>', b'=') => (TokenKind::UShrAssign, 4),
        (b'>', b'>', b'>', _) => (TokenKind::UShr, 3),
        (b'.', b'.', b'.', _) => (TokenKind::DotDotDot, 3),
        (b'.', b'.', b'=', _) => (TokenKind::DotDotEq, 3),
        (b'/', b'/', b'=', _) => (TokenKind::FloorDivAssign, 3),
        (b'*', b'*', b'=', _) => (TokenKind::PowAssign, 3),
        (b'<', b'<', b'=', _) => (TokenKind::ShlAssign, 3),
        (b'>', b'>', b'=', _) => (TokenKind::ShrAssign, 3),
        (b'/', b'/', _, _) => (TokenKind::FloorDiv, 2),
        (b'*', b'*', _, _) => (TokenKind::Pow, 2),
        (b'+', b'+', _, _) => (TokenKind::PlusPlus, 2),
        (b'-', b'-', _, _) => (TokenKind::MinusMinus, 2),
        (b'+', b'=', _, _) => (TokenKind::PlusAssign, 2),
        (b'-', b'=', _, _) => (TokenKind::MinusAssign, 2),
        (b'*', b'=', _, _) => (TokenKind::StarAssign, 2),
        (b'/', b'=', _, _) => (TokenKind::SlashAssign, 2),
        (b'%', b'=', _, _) => (TokenKind::PercentAssign, 2),
        (b'&', b'=', _, _) => (TokenKind::BitAndAssign, 2),
        (b'|', b'=', _, _) => (TokenKind::BitOrAssign, 2),
        (b'^', b'=', _, _) => (TokenKind::BitXorAssign, 2),
        (b'=', b'=', _, _) => (TokenKind::Eq, 2),
        (b'!', b'=', _, _) => (TokenKind::Ne, 2),
        (b'<', b'=', _, _) => (TokenKind::Le, 2),
        (b'>', b'=', _, _) => (TokenKind::Ge, 2),
        (b'=', b'~', _, _) => (TokenKind::RegexMatch, 2),
        (b'=', b'>', _, _) => (TokenKind::FatArrow, 2),
        (b'&', b'&', _, _) => (TokenKind::AndAnd, 2),
        (b'|', b'|', _, _) => (TokenKind::OrOr, 2),
        (b'?', b'?', _, _) => (TokenKind::NullCoalesce, 2),
        (b'<', b'<', _, _) => (TokenKind::Shl, 2),
        (b'>', b'>', _, _) => (TokenKind::Shr, 2),
        (b'.', b'.', _, _) => (TokenKind::DotDot, 2),
        (b'+', _, _, _) => (TokenKind::Plus, 1),
        (b'-', _, _, _) => (TokenKind::Minus, 1),
        (b'*', _, _, _) => (TokenKind::Star, 1),
        (b'/', _, _, _) => (TokenKind::Slash, 1),
        (b'%', _, _, _) => (TokenKind::Percent, 1),
        (b'=', _, _, _) => (TokenKind::Assign, 1),
        (b'<', _, _, _) => (TokenKind::Lt, 1),
        (b'>', _, _, _) => (TokenKind::Gt, 1),
        (b'!', _, _, _) => (TokenKind::Bang, 1),
        (b'&', _, _, _) => (TokenKind::BitAnd, 1),
        (b'|', _, _, _) => (TokenKind::BitOr, 1),
        (b'^', _, _, _) => (TokenKind::BitXor, 1),
        (b'~', _, _, _) => (TokenKind::BitNot, 1),
        (b'?', _, _, _) => (TokenKind::Question, 1),
        (b':', _, _, _) => (TokenKind::Colon, 1),
        (b'.', _, _, _) => (TokenKind::Dot, 1),
        (b',', _, _, _) => (TokenKind::Comma, 1),
        (b';', _, _, _) => (TokenKind::Semi, 1),
        (b'(', _, _, _) => (TokenKind::LParen, 1),
        (b')', _, _, _) => (TokenKind::RParen, 1),
        (b'{', _, _, _) => (TokenKind::LBrace, 1),
        (b'}', _, _, _) => (TokenKind::RBrace, 1),
        (b'[', _, _, _) => (TokenKind::LBracket, 1),
        (b']', _, _, _) => (TokenKind::RBracket, 1),
        _ => {
            return Err(ReshError::at(
                format!("unexpected character '{}'", b as char),
                line,
                start_col,
            ));
        }
    };
    *i += len;
    *col += len as u32;
    Ok(kind)
}
