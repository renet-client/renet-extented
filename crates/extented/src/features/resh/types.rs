//! Standard data type operations, conversions, formatting, regex matching, and methods.

use std::cmp::Ordering;
use std::collections::HashMap;

use super::gc::{Heap, HeapObj};
use super::value::{BuiltinId, GcRef, ReshError, Value};

const REGEX_MAX_STEPS: usize = 25_000;

/// Evaluates non-algebra type builtins (`typeof`, `int`, `parse_int`, `range`, etc.).
pub fn call_type_builtin(id: BuiltinId, args: &[Value], heap: &mut Heap) -> Result<Value, ReshError> {
    match id {
        BuiltinId::TypeOf => {
            arity(args, 1, 1, "typeof")?;
            let label = match args[0] {
                Value::Null => "null",
                Value::Bool(_) => "bool",
                Value::Int(_) => "int",
                Value::Float(_) => "float",
                Value::Vec2(_) => "vec2",
                Value::HostProxy(_) => "proxy",
                Value::Builtin(_) => "define",
                Value::Obj(r) => match heap.get(r) {
                    Some(HeapObj::String(_)) => "string",
                    Some(HeapObj::List(_)) => "list",
                    Some(HeapObj::Map(_)) => "map",
                    Some(HeapObj::Closure(_)) => "define",
                    Some(HeapObj::Upvalue(_)) | None => "null",
                },
            };
            Ok(Value::Obj(heap.alloc_string(label)?))
        }
        BuiltinId::IsNull => unary_pred(args, "is_null", matches!(args.first(), Some(Value::Null))),
        BuiltinId::IsBool => unary_pred(args, "is_bool", matches!(args.first(), Some(Value::Bool(_)))),
        BuiltinId::IsInt => unary_pred(args, "is_int", matches!(args.first(), Some(Value::Int(_)))),
        BuiltinId::IsFloat => unary_pred(args, "is_float", matches!(args.first(), Some(Value::Float(_)))),
        BuiltinId::IsNum => unary_pred(
            args,
            "is_num",
            matches!(args.first(), Some(Value::Int(_) | Value::Float(_))),
        ),
        BuiltinId::IsStr => {
            arity(args, 1, 1, "is_str")?;
            Ok(Value::Bool(matches!(
                args[0],
                Value::Obj(r) if matches!(heap.get(r), Some(HeapObj::String(_)))
            )))
        }
        BuiltinId::IsVec2 => unary_pred(args, "is_vec2", matches!(args.first(), Some(Value::Vec2(_)))),
        BuiltinId::IsList => {
            arity(args, 1, 1, "is_list")?;
            Ok(Value::Bool(matches!(
                args[0],
                Value::Obj(r) if matches!(heap.get(r), Some(HeapObj::List(_)))
            )))
        }
        BuiltinId::IsMap => {
            arity(args, 1, 1, "is_map")?;
            Ok(Value::Bool(matches!(
                args[0],
                Value::Obj(r) if matches!(heap.get(r), Some(HeapObj::Map(_)))
            )))
        }
        BuiltinId::IsFn => {
            arity(args, 1, 1, "is_fn")?;
            Ok(Value::Bool(match args[0] {
                Value::Builtin(_) => true,
                Value::Obj(r) => matches!(heap.get(r), Some(HeapObj::Closure(_))),
                _ => false,
            }))
        }
        BuiltinId::ToInt => {
            arity(args, 1, 1, "int")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Float(f) => {
                    if !f.is_finite() {
                        Err(ReshError::new("int: cannot convert non-finite float"))
                    } else {
                        Ok(Value::Int(f.trunc() as i64))
                    }
                }
                Value::Bool(b) => Ok(Value::Int(i64::from(b))),
                Value::Obj(r) => {
                    let s = heap
                        .as_str(r)
                        .ok_or_else(|| ReshError::new("int: unsupported type"))?;
                    parse_int_str(s, 10)
                        .ok_or_else(|| ReshError::new(format!("int: invalid integer '{s}'")))
                        .map(Value::Int)
                }
                _ => Err(ReshError::new("int: unsupported type")),
            }
        }
        BuiltinId::ToFloat => {
            arity(args, 1, 1, "float")?;
            match args[0] {
                Value::Float(f) => Ok(Value::Float(f)),
                Value::Int(n) => Ok(Value::Float(n as f64)),
                Value::Bool(b) => Ok(Value::Float(if b { 1.0 } else { 0.0 })),
                Value::Obj(r) => {
                    let s = heap
                        .as_str(r)
                        .ok_or_else(|| ReshError::new("float: unsupported type"))?;
                    s.trim()
                        .parse::<f64>()
                        .map(Value::Float)
                        .map_err(|_| ReshError::new(format!("float: invalid number '{s}'")))
                }
                _ => Err(ReshError::new("float: unsupported type")),
            }
        }
        BuiltinId::ToBool => {
            arity(args, 1, 1, "bool")?;
            Ok(Value::Bool(args[0].as_bool_truthy(heap)))
        }
        BuiltinId::ToStr => {
            arity(args, 1, 1, "str")?;
            let text = heap.format_value(args[0]);
            Ok(Value::Obj(heap.alloc_string(text)?))
        }
        BuiltinId::ParseInt => {
            arity(args, 1, 2, "parse_int")?;
            let base = if args.len() == 2 {
                args[1]
                    .as_i64()
                    .ok_or_else(|| ReshError::new("parse_int: base must be int"))?
            } else {
                10
            };
            if !(2..=36).contains(&base) {
                return Err(ReshError::new("parse_int: base must be in 2..=36"));
            }
            let Value::Obj(r) = args[0] else {
                return Err(ReshError::new("parse_int: expected string"));
            };
            let s = heap
                .as_str(r)
                .ok_or_else(|| ReshError::new("parse_int: expected string"))?;
            Ok(match parse_int_str(s, base as u32) {
                Some(n) => Value::Int(n),
                None => Value::Null,
            })
        }
        BuiltinId::ParseFloat => {
            arity(args, 1, 1, "parse_float")?;
            let Value::Obj(r) = args[0] else {
                return Err(ReshError::new("parse_float: expected string"));
            };
            let s = heap
                .as_str(r)
                .ok_or_else(|| ReshError::new("parse_float: expected string"))?;
            Ok(match s.trim().parse::<f64>() {
                Ok(f) => Value::Float(f),
                Err(_) => Value::Null,
            })
        }
        BuiltinId::Hex => {
            arity(args, 1, 1, "hex")?;
            let n = args[0]
                .as_i64()
                .ok_or_else(|| ReshError::new("hex: expected int"))?;
            let s = if n < 0 {
                format!("-0x{:x}", n.unsigned_abs())
            } else {
                format!("0x{n:x}")
            };
            Ok(Value::Obj(heap.alloc_string(s)?))
        }
        BuiltinId::Bin => {
            arity(args, 1, 1, "bin")?;
            let n = args[0]
                .as_i64()
                .ok_or_else(|| ReshError::new("bin: expected int"))?;
            let s = if n < 0 {
                format!("-0b{:b}", n.unsigned_abs())
            } else {
                format!("0b{n:b}")
            };
            Ok(Value::Obj(heap.alloc_string(s)?))
        }
        BuiltinId::Oct => {
            arity(args, 1, 1, "oct")?;
            let n = args[0]
                .as_i64()
                .ok_or_else(|| ReshError::new("oct: expected int"))?;
            let s = if n < 0 {
                format!("-0o{:o}", n.unsigned_abs())
            } else {
                format!("0o{n:o}")
            };
            Ok(Value::Obj(heap.alloc_string(s)?))
        }
        BuiltinId::Fixed => {
            arity(args, 1, 2, "fixed")?;
            let x = args[0]
                .as_f64()
                .ok_or_else(|| ReshError::new("fixed: expected number"))?;
            let digits = if args.len() == 2 {
                args[1]
                    .as_i64()
                    .ok_or_else(|| ReshError::new("fixed: digits must be int"))?
                    .clamp(0, 16) as usize
            } else {
                2
            };
            Ok(Value::Obj(heap.alloc_string(format!("{x:.digits$}"))?))
        }
        BuiltinId::Len => {
            arity(args, 1, 1, "len")?;
            let n = match args[0] {
                Value::Obj(r) => match heap.get(r) {
                    Some(HeapObj::String(s)) => s.chars().count() as i64,
                    Some(HeapObj::List(v)) => v.len() as i64,
                    Some(HeapObj::Map(m)) => m.len() as i64,
                    _ => return Err(ReshError::new("len: unsupported value type")),
                },
                _ => return Err(ReshError::new("len: unsupported value type")),
            };
            Ok(Value::Int(n))
        }
        BuiltinId::Range => {
            arity(args, 1, 3, "range")?;
            let (start, end, step) = match args.len() {
                1 => (0, req_int_val(args[0], "range")?, 1),
                2 => (
                    req_int_val(args[0], "range")?,
                    req_int_val(args[1], "range")?,
                    1,
                ),
                3 => (
                    req_int_val(args[0], "range")?,
                    req_int_val(args[1], "range")?,
                    req_int_val(args[2], "range")?,
                ),
                _ => unreachable!(),
            };
            if step == 0 {
                return Err(ReshError::new("range: step cannot be 0"));
            }
            let mut items = Vec::new();
            let mut cur = start;
            let limit = 100_000usize;
            while (step > 0 && cur < end) || (step < 0 && cur > end) {
                if items.len() >= limit {
                    return Err(ReshError::new("range: length limit exceeded (100000)"));
                }
                items.push(Value::Int(cur));
                match cur.checked_add(step) {
                    Some(next) => cur = next,
                    None => break,
                }
            }
            Ok(Value::Obj(heap.alloc_list(items)?))
        }
        BuiltinId::WrappingAdd | BuiltinId::WrappingSub | BuiltinId::WrappingMul => {
            arity(args, 2, 2, "wrapping_*")?;
            let a = req_int_val(args[0], "wrapping_*")?;
            let b = req_int_val(args[1], "wrapping_*")?;
            let out = match id {
                BuiltinId::WrappingAdd => a.wrapping_add(b),
                BuiltinId::WrappingSub => a.wrapping_sub(b),
                BuiltinId::WrappingMul => a.wrapping_mul(b),
                _ => unreachable!(),
            };
            Ok(Value::Int(out))
        }
        _ => Err(ReshError::new("internal: non-type builtin routed to types")),
    }
}

/// Formats a value using an optional interpolation format specifier (`:.2f`, `:08b`, `:#x`, etc.).
pub fn format_with_spec(val: Value, spec: &str, heap: &Heap) -> Result<String, ReshError> {
    if spec.is_empty() {
        return Ok(heap.format_value(val));
    }
    if let Some(rest) = spec.strip_prefix('.')
        && let Some(digits_str) = rest.strip_suffix('f')
        && let Ok(digits) = digits_str.parse::<usize>()
    {
        let num = val
            .as_f64()
            .ok_or_else(|| ReshError::new("format '.f' expects a number"))?;
        let d = digits.min(16);
        return Ok(format!("{num:.d$}"));
    }

    let alt = spec.starts_with('#');
    let body = spec.strip_prefix('#').unwrap_or(spec);
    let (zero_pad, width, kind) = if let Some(last) = body.chars().last() {
        let prefix = &body[..body.len() - last.len_utf8()];
        let zp = prefix.starts_with('0');
        let w = if prefix.is_empty() {
            0usize
        } else {
            prefix
                .parse::<usize>()
                .map_err(|_| ReshError::new(format!("invalid format specifier '{spec}'")))?
        };
        (zp, w, last)
    } else {
        return Ok(heap.format_value(val));
    };

    let n = val
        .as_i64()
        .ok_or_else(|| ReshError::new(format!("format '{spec}' expects int")))?;
    let sign = if n < 0 { "-" } else { "" };
    let abs = n.unsigned_abs();
    let (prefix, digits) = match kind {
        'b' => (if alt { "0b" } else { "" }, format!("{abs:b}")),
        'o' => (if alt { "0o" } else { "" }, format!("{abs:o}")),
        'x' => (if alt { "0x" } else { "" }, format!("{abs:x}")),
        'X' => (if alt { "0x" } else { "" }, format!("{abs:X}")),
        'd' => ("", format!("{abs}")),
        _ => return Err(ReshError::new(format!("unknown format specifier '{spec}'"))),
    };

    let total_len = sign.len() + prefix.len() + digits.len();
    if width <= total_len {
        return Ok(format!("{sign}{prefix}{digits}"));
    }
    let pad = width - total_len;
    if zero_pad {
        Ok(format!("{sign}{prefix}{}{digits}", "0".repeat(pad)))
    } else {
        Ok(format!("{}{sign}{prefix}{digits}", " ".repeat(pad)))
    }
}

pub fn resolve_index(idx: i64, len: usize) -> Result<usize, ReshError> {
    let i = if idx < 0 {
        (len as i64) + idx
    } else {
        idx
    };
    if i < 0 || (i as usize) >= len {
        return Err(ReshError::new(format!(
            "index {idx} out of bounds for length {len}"
        )));
    }
    Ok(i as usize)
}

pub fn resolve_slice_bounds(
    start: Option<i64>,
    end: Option<i64>,
    inclusive: bool,
    len: usize,
) -> (usize, usize) {
    let clamp_pos = |raw: i64| -> usize {
        let p = if raw < 0 { (len as i64) + raw } else { raw };
        p.clamp(0, len as i64) as usize
    };
    let s = start.map_or(0, clamp_pos);
    let mut e = end.map_or(len, clamp_pos);
    if inclusive && end.is_some() {
        e = (e + 1).min(len);
    }
    if e < s {
        (s, s)
    } else {
        (s, e)
    }
}

/// Dispatches non-higher-order methods on `string`, `list`, and `map`.
pub fn call_value_method(
    recv: Value,
    method: &str,
    args: &[Value],
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    let Value::Obj(r) = recv else {
        return Err(ReshError::new(format!(
            "method '{method}' is not available on this value"
        )));
    };
    let kind = match heap.get(r) {
        Some(HeapObj::String(_)) => 0,
        Some(HeapObj::List(_)) => 1,
        Some(HeapObj::Map(_)) => 2,
        _ => {
            return Err(ReshError::new(format!(
                "method '{method}' is not available on this object"
            )));
        }
    };
    match kind {
        0 => call_string_method(r, method, args, heap),
        1 => call_list_method(r, method, args, heap),
        2 => call_map_method(r, method, args, heap),
        _ => unreachable!(),
    }
}

fn call_string_method(
    r: GcRef,
    method: &str,
    args: &[Value],
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    let s = heap
        .as_str(r)
        .ok_or_else(|| ReshError::new("expected string"))?
        .to_owned();
    match method {
        "len" => {
            arity(args, 0, 0, "str.len")?;
            Ok(Value::Int(s.chars().count() as i64))
        }
        "byte_len" => {
            arity(args, 0, 0, "str.byte_len")?;
            Ok(Value::Int(s.len() as i64))
        }
        "is_empty" => {
            arity(args, 0, 0, "str.is_empty")?;
            Ok(Value::Bool(s.is_empty()))
        }
        "contains" => {
            arity(args, 1, 1, "str.contains")?;
            let pat = req_str(args[0], heap, "str.contains")?;
            Ok(Value::Bool(s.contains(&pat)))
        }
        "starts_with" => {
            arity(args, 1, 1, "str.starts_with")?;
            let pat = req_str(args[0], heap, "str.starts_with")?;
            Ok(Value::Bool(s.starts_with(&pat)))
        }
        "ends_with" => {
            arity(args, 1, 1, "str.ends_with")?;
            let pat = req_str(args[0], heap, "str.ends_with")?;
            Ok(Value::Bool(s.ends_with(&pat)))
        }
        "index_of" => {
            arity(args, 1, 1, "str.index_of")?;
            let pat = req_str(args[0], heap, "str.index_of")?;
            let idx = s
                .find(&pat)
                .map(|byte_idx| s[..byte_idx].chars().count() as i64)
                .unwrap_or(-1);
            Ok(Value::Int(idx))
        }
        "slice" => {
            arity(args, 1, 2, "str.slice")?;
            let chars: Vec<char> = s.chars().collect();
            let start = Some(req_int_val(args[0], "str.slice")?);
            let end = (args.len() == 2)
                .then(|| req_int_val(args[1], "str.slice"))
                .transpose()?;
            let (a, b) = resolve_slice_bounds(start, end, false, chars.len());
            let sub: String = chars[a..b].iter().collect();
            Ok(Value::Obj(heap.alloc_string(sub)?))
        }
        "split" => {
            arity(args, 0, 1, "str.split")?;
            let parts: Vec<String> = if args.is_empty() {
                s.split_whitespace().map(str::to_owned).collect()
            } else {
                let sep = req_str(args[0], heap, "str.split")?;
                if sep.is_empty() {
                    s.chars().map(|c| c.to_string()).collect()
                } else {
                    s.split(&sep).map(str::to_owned).collect()
                }
            };
            let mut vals = Vec::with_capacity(parts.len());
            for p in parts {
                vals.push(Value::Obj(heap.alloc_string(p)?));
            }
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "lines" => {
            arity(args, 0, 0, "str.lines")?;
            let mut vals = Vec::new();
            for l in s.lines() {
                vals.push(Value::Obj(heap.alloc_string(l)?));
            }
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "trim" => {
            arity(args, 0, 0, "str.trim")?;
            Ok(Value::Obj(heap.alloc_string(s.trim())?))
        }
        "trim_start" => {
            arity(args, 0, 0, "str.trim_start")?;
            Ok(Value::Obj(heap.alloc_string(s.trim_start())?))
        }
        "trim_end" => {
            arity(args, 0, 0, "str.trim_end")?;
            Ok(Value::Obj(heap.alloc_string(s.trim_end())?))
        }
        "to_lower" => {
            arity(args, 0, 0, "str.to_lower")?;
            Ok(Value::Obj(heap.alloc_string(s.to_lowercase())?))
        }
        "to_upper" => {
            arity(args, 0, 0, "str.to_upper")?;
            Ok(Value::Obj(heap.alloc_string(s.to_uppercase())?))
        }
        "replace" => {
            arity(args, 2, 2, "str.replace")?;
            let from = req_str(args[0], heap, "str.replace")?;
            let to = req_str(args[1], heap, "str.replace")?;
            Ok(Value::Obj(heap.alloc_string(s.replace(&from, &to))?))
        }
        "repeat" => {
            arity(args, 1, 1, "str.repeat")?;
            let n = req_int_val(args[0], "str.repeat")?;
            if n < 0 || n > 100_000 {
                return Err(ReshError::new("str.repeat: count out of range (0..=100000)"));
            }
            Ok(Value::Obj(heap.alloc_string(s.repeat(n as usize))?))
        }
        "pad_left" | "pad_right" => {
            arity(args, 1, 2, method)?;
            let width = req_int_val(args[0], method)?.clamp(0, 100_000) as usize;
            let fill = if args.len() == 2 {
                let f = req_str(args[1], heap, method)?;
                f.chars().next().unwrap_or(' ')
            } else {
                ' '
            };
            let cur_len = s.chars().count();
            if cur_len >= width {
                return Ok(Value::Obj(r));
            }
            let pad: String = std::iter::repeat_n(fill, width - cur_len).collect();
            let out = if method == "pad_left" {
                format!("{pad}{s}")
            } else {
                format!("{s}{pad}")
            };
            Ok(Value::Obj(heap.alloc_string(out)?))
        }
        "chars" => {
            arity(args, 0, 0, "str.chars")?;
            let mut vals = Vec::new();
            for c in s.chars() {
                vals.push(Value::Obj(heap.alloc_string(c.to_string())?));
            }
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "bytes" => {
            arity(args, 0, 0, "str.bytes")?;
            let vals: Vec<Value> = s.bytes().map(|b| Value::Int(b as i64)).collect();
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "regex_match" => {
            arity(args, 1, 1, "str.regex_match")?;
            let pat = req_str(args[0], heap, "str.regex_match")?;
            Ok(Value::Bool(regex_is_match(&s, &pat)?))
        }
        "regex_find" => {
            arity(args, 1, 1, "str.regex_find")?;
            let pat = req_str(args[0], heap, "str.regex_find")?;
            match regex_find(&s, &pat)? {
                Some((a, b)) => Ok(Value::Obj(heap.alloc_string(&s[a..b])?)),
                None => Ok(Value::Null),
            }
        }
        "regex_replace" => {
            arity(args, 2, 2, "str.regex_replace")?;
            let pat = req_str(args[0], heap, "str.regex_replace")?;
            let repl = req_str(args[1], heap, "str.regex_replace")?;
            let out = regex_replace_all(&s, &pat, &repl)?;
            Ok(Value::Obj(heap.alloc_string(out)?))
        }
        _ => Err(ReshError::new(format!("unknown string method '{method}'"))),
    }
}

fn call_list_method(
    r: GcRef,
    method: &str,
    args: &[Value],
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    match method {
        "len" => {
            arity(args, 0, 0, "list.len")?;
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Int(v.len() as i64))
        }
        "is_empty" => {
            arity(args, 0, 0, "list.is_empty")?;
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Bool(v.is_empty()))
        }
        "get" => {
            arity(args, 1, 2, "list.get")?;
            let idx = req_int_val(args[0], "list.get")?;
            let default = args.get(1).copied().unwrap_or(Value::Null);
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            let pos = if idx < 0 {
                (v.len() as i64) + idx
            } else {
                idx
            };
            if pos >= 0 && (pos as usize) < v.len() {
                Ok(v[pos as usize])
            } else {
                Ok(default)
            }
        }
        "push" | "append" => {
            arity(args, 1, 1, "list.push")?;
            let val = args[0];
            if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                v.push(val);
            }
            heap.sync_size(r);
            Ok(Value::Obj(r))
        }
        "pop" => {
            arity(args, 0, 0, "list.pop")?;
            let val = if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                v.pop()
                    .ok_or_else(|| ReshError::new("list.pop: list is empty"))?
            } else {
                unreachable!();
            };
            heap.sync_size(r);
            Ok(val)
        }
        "insert" => {
            arity(args, 2, 2, "list.insert")?;
            let idx = req_int_val(args[0], "list.insert")?;
            let val = args[1];
            if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                let len = v.len() as i64;
                let pos = if idx < 0 { len + idx } else { idx };
                if pos < 0 || pos > len {
                    return Err(ReshError::new("list.insert: index out of bounds"));
                }
                v.insert(pos as usize, val);
            }
            heap.sync_size(r);
            Ok(Value::Obj(r))
        }
        "remove" => {
            arity(args, 1, 1, "list.remove")?;
            let idx = req_int_val(args[0], "list.remove")?;
            let out = if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                let pos = resolve_index(idx, v.len())?;
                v.remove(pos)
            } else {
                unreachable!();
            };
            heap.sync_size(r);
            Ok(out)
        }
        "clear" => {
            arity(args, 0, 0, "list.clear")?;
            if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                v.clear();
            }
            heap.sync_size(r);
            Ok(Value::Null)
        }
        "clone" => {
            arity(args, 0, 0, "list.clone")?;
            let items = match heap.get(r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => unreachable!(),
            };
            Ok(Value::Obj(heap.alloc_list(items)?))
        }
        "reverse" => {
            arity(args, 0, 0, "list.reverse")?;
            if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                v.reverse();
            }
            Ok(Value::Obj(r))
        }
        "sort" => {
            arity(args, 0, 0, "list.sort")?;
            let mut items = match heap.get(r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => unreachable!(),
            };
            let mut sort_err = None;
            items.sort_by(|&a, &b| match compare_values(a, b, heap) {
                Ok(ord) => ord,
                Err(e) => {
                    if sort_err.is_none() {
                        sort_err = Some(e);
                    }
                    Ordering::Equal
                }
            });
            if let Some(e) = sort_err {
                return Err(e);
            }
            if let Some(HeapObj::List(v)) = heap.get_mut(r) {
                *v = items;
            }
            Ok(Value::Obj(r))
        }
        "contains" => {
            arity(args, 1, 1, "list.contains")?;
            let target = args[0];
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Bool(v.iter().any(|&item| heap.deep_eq(item, target))))
        }
        "index_of" => {
            arity(args, 1, 1, "list.index_of")?;
            let target = args[0];
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            let idx = v
                .iter()
                .position(|&item| heap.deep_eq(item, target))
                .map(|i| i as i64)
                .unwrap_or(-1);
            Ok(Value::Int(idx))
        }
        "count" => {
            arity(args, 1, 1, "list.count")?;
            let target = args[0];
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            let n = v.iter().filter(|&&item| heap.deep_eq(item, target)).count();
            Ok(Value::Int(n as i64))
        }
        "slice" => {
            arity(args, 1, 2, "list.slice")?;
            let start = Some(req_int_val(args[0], "list.slice")?);
            let end = (args.len() == 2)
                .then(|| req_int_val(args[1], "list.slice"))
                .transpose()?;
            let sliced = match heap.get(r) {
                Some(HeapObj::List(v)) => {
                    let (a, b) = resolve_slice_bounds(start, end, false, v.len());
                    v[a..b].to_vec()
                }
                _ => unreachable!(),
            };
            Ok(Value::Obj(heap.alloc_list(sliced)?))
        }
        "flatten" => {
            arity(args, 0, 0, "list.flatten")?;
            let items = match heap.get(r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => unreachable!(),
            };
            let mut out = Vec::new();
            for item in items {
                if let Value::Obj(child) = item
                    && let Some(HeapObj::List(inner)) = heap.get(child)
                {
                    out.extend_from_slice(inner);
                } else {
                    out.push(item);
                }
            }
            Ok(Value::Obj(heap.alloc_list(out)?))
        }
        "join" => {
            arity(args, 0, 1, "list.join")?;
            let sep = if args.is_empty() {
                String::new()
            } else {
                req_str(args[0], heap, "list.join")?
            };
            let Some(HeapObj::List(v)) = heap.get(r) else {
                unreachable!();
            };
            let parts: Vec<String> = v.iter().map(|&item| heap.format_value(item)).collect();
            Ok(Value::Obj(heap.alloc_string(parts.join(&sep))?))
        }
        "zip" => {
            arity(args, 1, 1, "list.zip")?;
            let Value::Obj(other_r) = args[0] else {
                return Err(ReshError::new("list.zip: expected list"));
            };
            let left = match heap.get(r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => unreachable!(),
            };
            let right = match heap.get(other_r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => return Err(ReshError::new("list.zip: expected list")),
            };
            let n = left.len().min(right.len());
            let mut pairs = Vec::with_capacity(n);
            for i in 0..n {
                let p = heap.alloc_list(vec![left[i], right[i]])?;
                pairs.push(Value::Obj(p));
            }
            Ok(Value::Obj(heap.alloc_list(pairs)?))
        }
        "enumerate" => {
            arity(args, 0, 0, "list.enumerate")?;
            let items = match heap.get(r) {
                Some(HeapObj::List(v)) => v.clone(),
                _ => unreachable!(),
            };
            let mut pairs = Vec::with_capacity(items.len());
            for (i, item) in items.into_iter().enumerate() {
                let p = heap.alloc_list(vec![Value::Int(i as i64), item])?;
                pairs.push(Value::Obj(p));
            }
            Ok(Value::Obj(heap.alloc_list(pairs)?))
        }
        _ => Err(ReshError::new(format!("unknown list method '{method}'"))),
    }
}

fn call_map_method(
    r: GcRef,
    method: &str,
    args: &[Value],
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    match method {
        "len" => {
            arity(args, 0, 0, "map.len")?;
            let Some(HeapObj::Map(m)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Int(m.len() as i64))
        }
        "is_empty" => {
            arity(args, 0, 0, "map.is_empty")?;
            let Some(HeapObj::Map(m)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Bool(m.is_empty()))
        }
        "has" => {
            arity(args, 1, 1, "map.has")?;
            let key = req_str(args[0], heap, "map.has")?;
            let Some(HeapObj::Map(m)) = heap.get(r) else {
                unreachable!();
            };
            Ok(Value::Bool(m.contains_key(&key)))
        }
        "get" => {
            arity(args, 1, 2, "map.get")?;
            let key = req_str(args[0], heap, "map.get")?;
            let default = args.get(1).copied().unwrap_or(Value::Null);
            let Some(HeapObj::Map(m)) = heap.get(r) else {
                unreachable!();
            };
            Ok(m.get(&key).copied().unwrap_or(default))
        }
        "remove" => {
            arity(args, 1, 1, "map.remove")?;
            let key = req_str(args[0], heap, "map.remove")?;
            let out = match heap.get_mut(r) {
                Some(HeapObj::Map(m)) => m.remove(&key).unwrap_or(Value::Null),
                _ => unreachable!(),
            };
            heap.sync_size(r);
            Ok(out)
        }
        "clear" => {
            arity(args, 0, 0, "map.clear")?;
            if let Some(HeapObj::Map(m)) = heap.get_mut(r) {
                m.clear();
            }
            heap.sync_size(r);
            Ok(Value::Null)
        }
        "clone" => {
            arity(args, 0, 0, "map.clone")?;
            let cloned: HashMap<String, Value> = match heap.get(r) {
                Some(HeapObj::Map(m)) => m.clone(),
                _ => unreachable!(),
            };
            Ok(Value::Obj(heap.alloc_map(cloned)?))
        }
        "keys" => {
            arity(args, 0, 0, "map.keys")?;
            let mut keys: Vec<String> = match heap.get(r) {
                Some(HeapObj::Map(m)) => m.keys().cloned().collect(),
                _ => unreachable!(),
            };
            keys.sort();
            let mut vals = Vec::with_capacity(keys.len());
            for k in keys {
                vals.push(Value::Obj(heap.alloc_string(k)?));
            }
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "values" => {
            arity(args, 0, 0, "map.values")?;
            let mut pairs: Vec<(String, Value)> = match heap.get(r) {
                Some(HeapObj::Map(m)) => m.iter().map(|(k, &v)| (k.clone(), v)).collect(),
                _ => unreachable!(),
            };
            pairs.sort_by(|a, b| a.0.cmp(&b.0));
            let vals: Vec<Value> = pairs.into_iter().map(|(_, v)| v).collect();
            Ok(Value::Obj(heap.alloc_list(vals)?))
        }
        "entries" => {
            arity(args, 0, 0, "map.entries")?;
            let mut pairs: Vec<(String, Value)> = match heap.get(r) {
                Some(HeapObj::Map(m)) => m.iter().map(|(k, &v)| (k.clone(), v)).collect(),
                _ => unreachable!(),
            };
            pairs.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out = Vec::with_capacity(pairs.len());
            for (k, v) in pairs {
                let ks = Value::Obj(heap.alloc_string(k)?);
                let pair = heap.alloc_list(vec![ks, v])?;
                out.push(Value::Obj(pair));
            }
            Ok(Value::Obj(heap.alloc_list(out)?))
        }
        _ => Err(ReshError::new(format!("unknown map method '{method}'"))),
    }
}

pub fn compare_values(a: Value, b: Value, heap: &Heap) -> Result<Ordering, ReshError> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x.cmp(&y)),
        (Value::Int(x), Value::Float(y)) => (x as f64)
            .partial_cmp(&y)
            .ok_or_else(|| ReshError::new("cannot compare NAN")),
        (Value::Float(x), Value::Int(y)) => x
            .partial_cmp(&(y as f64))
            .ok_or_else(|| ReshError::new("cannot compare NAN")),
        (Value::Float(x), Value::Float(y)) => x
            .partial_cmp(&y)
            .ok_or_else(|| ReshError::new("cannot compare NAN")),
        (Value::Bool(x), Value::Bool(y)) => Ok(x.cmp(&y)),
        (Value::Obj(ra), Value::Obj(rb)) => match (heap.get(ra), heap.get(rb)) {
            (Some(HeapObj::String(sa)), Some(HeapObj::String(sb))) => Ok(sa.cmp(sb)),
            _ => Err(ReshError::new("cannot order these values")),
        },
        _ => Err(ReshError::new("cannot order values of incompatible types")),
    }
}

fn parse_int_str(s: &str, base: u32) -> Option<i64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };
    let (radix, digits) = if base == 10 {
        if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, h)
        } else if let Some(b) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            (2, b)
        } else if let Some(o) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
            (8, o)
        } else {
            (10, rest)
        }
    } else {
        (base, rest)
    };
    let clean: String = digits.chars().filter(|&c| c != '_').collect();
    if clean.is_empty() {
        return None;
    }
    let val = u64::from_str_radix(&clean, radix).ok()?;
    if neg {
        if val == (i64::MIN as i128).unsigned_abs() as u64 {
            Some(i64::MIN)
        } else {
            i64::try_from(val).ok().map(|v| -v)
        }
    } else {
        i64::try_from(val).ok()
    }
}

fn arity(args: &[Value], min: usize, max: usize, name: &str) -> Result<(), ReshError> {
    if args.len() < min || args.len() > max {
        return Err(ReshError::new(format!(
            "{name}: expected {min}..={max} args, got {}",
            args.len()
        )));
    }
    Ok(())
}

fn unary_pred(args: &[Value], name: &str, matched: bool) -> Result<Value, ReshError> {
    arity(args, 1, 1, name)?;
    Ok(Value::Bool(matched))
}

fn req_int_val(val: Value, name: &str) -> Result<i64, ReshError> {
    val.as_i64()
        .ok_or_else(|| ReshError::new(format!("{name}: expected int")))
}

fn req_str(val: Value, heap: &Heap, name: &str) -> Result<String, ReshError> {
    match val {
        Value::Obj(r) => heap
            .as_str(r)
            .map(str::to_owned)
            .ok_or_else(|| ReshError::new(format!("{name}: expected string"))),
        _ => Err(ReshError::new(format!("{name}: expected string"))),
    }
}

// --- Self-contained bounded regex engine for `=~`, `regex_match`, `regex_find`, `regex_replace` ---

#[derive(Clone, Debug)]
enum ClassItem {
    Single(char),
    Range(char, char),
    Digit,
    NonDigit,
    Word,
    NonWord,
    Space,
    NonSpace,
}

#[derive(Clone, Debug)]
enum Atom {
    Any,
    Literal(char),
    Class { negated: bool, items: Vec<ClassItem> },
    AnchorStart,
    AnchorEnd,
    Group(Vec<Vec<Node>>),
}

#[derive(Clone, Debug)]
struct Node {
    atom: Atom,
    min: usize,
    max: Option<usize>,
}

fn parse_regex(pat: &str) -> Result<Vec<Vec<Node>>, ReshError> {
    let chars: Vec<char> = pat.chars().collect();
    let mut pos = 0usize;
    let alts = parse_alts(&chars, &mut pos, false)?;
    Ok(alts)
}

fn parse_alts(chars: &[char], pos: &mut usize, in_group: bool) -> Result<Vec<Vec<Node>>, ReshError> {
    let mut branches = Vec::new();
    let mut cur = Vec::new();
    while *pos < chars.len() {
        let ch = chars[*pos];
        if in_group && ch == ')' {
            *pos += 1;
            branches.push(cur);
            return Ok(branches);
        }
        if ch == '|' {
            *pos += 1;
            branches.push(cur);
            cur = Vec::new();
            continue;
        }
        let atom = match ch {
            '^' => {
                *pos += 1;
                cur.push(Node {
                    atom: Atom::AnchorStart,
                    min: 1,
                    max: Some(1),
                });
                continue;
            }
            '$' => {
                *pos += 1;
                cur.push(Node {
                    atom: Atom::AnchorEnd,
                    min: 1,
                    max: Some(1),
                });
                continue;
            }
            '.' => {
                *pos += 1;
                Atom::Any
            }
            '(' => {
                *pos += 1;
                Atom::Group(parse_alts(chars, pos, true)?)
            }
            '[' => parse_char_class(chars, pos)?,
            '\\' => parse_escape_atom(chars, pos)?,
            c => {
                *pos += 1;
                Atom::Literal(c)
            }
        };
        let (min, max) = parse_quantifier(chars, pos)?;
        cur.push(Node { atom, min, max });
    }
    if in_group {
        return Err(ReshError::new("regex: unclosed '('"));
    }
    branches.push(cur);
    Ok(branches)
}

fn parse_escape_atom(chars: &[char], pos: &mut usize) -> Result<Atom, ReshError> {
    *pos += 1;
    let Some(&esc) = chars.get(*pos) else {
        return Err(ReshError::new("regex: trailing '\\'"));
    };
    *pos += 1;
    Ok(match esc {
        'd' => Atom::Class {
            negated: false,
            items: vec![ClassItem::Digit],
        },
        'D' => Atom::Class {
            negated: true,
            items: vec![ClassItem::Digit],
        },
        'w' => Atom::Class {
            negated: false,
            items: vec![ClassItem::Word],
        },
        'W' => Atom::Class {
            negated: true,
            items: vec![ClassItem::Word],
        },
        's' => Atom::Class {
            negated: false,
            items: vec![ClassItem::Space],
        },
        'S' => Atom::Class {
            negated: true,
            items: vec![ClassItem::Space],
        },
        'n' => Atom::Literal('\n'),
        'r' => Atom::Literal('\r'),
        't' => Atom::Literal('\t'),
        c => Atom::Literal(c),
    })
}

fn parse_char_class(chars: &[char], pos: &mut usize) -> Result<Atom, ReshError> {
    *pos += 1;
    let negated = chars.get(*pos) == Some(&'^');
    if negated {
        *pos += 1;
    }
    let mut items = Vec::new();
    while *pos < chars.len() {
        if chars[*pos] == ']' && !items.is_empty() {
            *pos += 1;
            return Ok(Atom::Class { negated, items });
        }
        let item = if chars[*pos] == '\\' {
            *pos += 1;
            let Some(&esc) = chars.get(*pos) else {
                return Err(ReshError::new("regex: unclosed '['"));
            };
            *pos += 1;
            match esc {
                'd' => ClassItem::Digit,
                'D' => ClassItem::NonDigit,
                'w' => ClassItem::Word,
                'W' => ClassItem::NonWord,
                's' => ClassItem::Space,
                'S' => ClassItem::NonSpace,
                'n' => ClassItem::Single('\n'),
                't' => ClassItem::Single('\t'),
                c => ClassItem::Single(c),
            }
        } else {
            let start = chars[*pos];
            *pos += 1;
            if *pos + 1 < chars.len() && chars[*pos] == '-' && chars[*pos + 1] != ']' {
                *pos += 1;
                let end = chars[*pos];
                *pos += 1;
                ClassItem::Range(start, end)
            } else {
                ClassItem::Single(start)
            }
        };
        items.push(item);
    }
    Err(ReshError::new("regex: unclosed '['"))
}

fn parse_quantifier(chars: &[char], pos: &mut usize) -> Result<(usize, Option<usize>), ReshError> {
    let Some(&c) = chars.get(*pos) else {
        return Ok((1, Some(1)));
    };
    match c {
        '*' => {
            *pos += 1;
            Ok((0, None))
        }
        '+' => {
            *pos += 1;
            Ok((1, None))
        }
        '?' => {
            *pos += 1;
            Ok((0, Some(1)))
        }
        '{' => {
            let save = *pos;
            *pos += 1;
            let min = read_usize(chars, pos);
            let max = if chars.get(*pos) == Some(&',') {
                *pos += 1;
                if chars.get(*pos) == Some(&'}') {
                    None
                } else {
                    Some(read_usize(chars, pos).ok_or_else(|| ReshError::new("regex: bad {}"))?)
                }
            } else {
                min
            };
            if chars.get(*pos) != Some(&'}') || min.is_none() {
                *pos = save;
                return Ok((1, Some(1)));
            }
            *pos += 1;
            Ok((min.unwrap(), max))
        }
        _ => Ok((1, Some(1))),
    }
}

fn read_usize(chars: &[char], pos: &mut usize) -> Option<usize> {
    let start = *pos;
    while *pos < chars.len() && chars[*pos].is_ascii_digit() {
        *pos += 1;
    }
    if *pos == start {
        return None;
    }
    chars[start..*pos].iter().collect::<String>().parse().ok()
}

fn match_class(ch: char, negated: bool, items: &[ClassItem]) -> bool {
    let hit = items.iter().any(|item| match *item {
        ClassItem::Single(c) => ch == c,
        ClassItem::Range(a, b) => ch >= a && ch <= b,
        ClassItem::Digit => ch.is_ascii_digit(),
        ClassItem::NonDigit => !ch.is_ascii_digit(),
        ClassItem::Word => ch.is_ascii_alphanumeric() || ch == '_',
        ClassItem::NonWord => !(ch.is_ascii_alphanumeric() || ch == '_'),
        ClassItem::Space => ch.is_whitespace(),
        ClassItem::NonSpace => !ch.is_whitespace(),
    });
    if negated { !hit } else { hit }
}

fn match_branches(
    branches: &[Vec<Node>],
    hay: &[char],
    pos: usize,
    steps: &mut usize,
) -> Result<Option<usize>, ReshError> {
    for branch in branches {
        if let Some(end) = match_seq(branch, hay, pos, steps)? {
            return Ok(Some(end));
        }
    }
    Ok(None)
}

fn match_seq(
    seq: &[Node],
    hay: &[char],
    pos: usize,
    steps: &mut usize,
) -> Result<Option<usize>, ReshError> {
    *steps += 1;
    if *steps > REGEX_MAX_STEPS {
        return Err(ReshError::new("regex: complexity step limit exceeded"));
    }
    let Some((first, rest)) = seq.split_first() else {
        return Ok(Some(pos));
    };
    match &first.atom {
        Atom::AnchorStart => {
            if pos == 0 {
                match_seq(rest, hay, pos, steps)
            } else {
                Ok(None)
            }
        }
        Atom::AnchorEnd => {
            if pos == hay.len() {
                match_seq(rest, hay, pos, steps)
            } else {
                Ok(None)
            }
        }
        _ => {
            let mut positions = vec![pos];
            let max_reps = first.max.unwrap_or(hay.len().saturating_sub(pos) + 1);
            let mut cur_pos = pos;
            for _ in 0..max_reps {
                let next_pos = match &first.atom {
                    Atom::Any => (cur_pos < hay.len() && hay[cur_pos] != '\n').then_some(cur_pos + 1),
                    Atom::Literal(c) => (cur_pos < hay.len() && hay[cur_pos] == *c).then_some(cur_pos + 1),
                    Atom::Class { negated, items } => (cur_pos < hay.len()
                        && match_class(hay[cur_pos], *negated, items))
                    .then_some(cur_pos + 1),
                    Atom::Group(inner) => match_branches(inner, hay, cur_pos, steps)?,
                    Atom::AnchorStart | Atom::AnchorEnd => None,
                };
                let Some(np) = next_pos else { break };
                if np == cur_pos && positions.len() > first.min {
                    break;
                }
                cur_pos = np;
                positions.push(cur_pos);
            }
            for rep in (first.min..positions.len()).rev() {
                if let Some(end) = match_seq(rest, hay, positions[rep], steps)? {
                    return Ok(Some(end));
                }
            }
            Ok(None)
        }
    }
}

pub fn regex_is_match(text: &str, pat: &str) -> Result<bool, ReshError> {
    Ok(regex_find(text, pat)?.is_some())
}

pub fn regex_find(text: &str, pat: &str) -> Result<Option<(usize, usize)>, ReshError> {
    let branches = parse_regex(pat)?;
    let hay: Vec<char> = text.chars().collect();
    let byte_offsets: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut steps = 0usize;
    for start in 0..=hay.len() {
        if let Some(end) = match_branches(&branches, &hay, start, &mut steps)? {
            return Ok(Some((byte_offsets[start], byte_offsets[end])));
        }
    }
    Ok(None)
}

pub fn regex_replace_all(text: &str, pat: &str, repl: &str) -> Result<String, ReshError> {
    let branches = parse_regex(pat)?;
    let hay: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut steps = 0usize;
    let mut i = 0usize;
    while i <= hay.len() {
        if let Some(end) = match_branches(&branches, &hay, i, &mut steps)? {
            out.push_str(repl);
            if end > i {
                i = end;
                continue;
            }
        }
        if i == hay.len() {
            break;
        }
        out.push(hay[i]);
        i += 1;
    }
    Ok(out)
}
