//! Mathematical, bitwise, equation-solving, and 2D vector algebra core for ReShell.

use super::gc::Heap;
use super::value::{BuiltinId, ReshError, Value};

#[derive(Clone, Copy)]
pub struct CollisionQuery<'a> {
    pub width: i32,
    pub height: i32,
    pub is_solid_tile: &'a dyn Fn(i32, i32) -> bool,
}

fn req_num(args: &[Value], idx: usize, name: &str) -> Result<f64, ReshError> {
    args.get(idx)
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ReshError::new(format!("{name}: expected number at arg {}", idx + 1)))
}

fn req_int(args: &[Value], idx: usize, name: &str) -> Result<i64, ReshError> {
    args.get(idx)
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ReshError::new(format!("{name}: expected int at arg {}", idx + 1)))
}

fn req_vec2(args: &[Value], idx: usize, name: &str) -> Result<[f64; 2], ReshError> {
    args.get(idx)
        .and_then(|v| v.as_vec2())
        .ok_or_else(|| ReshError::new(format!("{name}: expected vec2 at arg {}", idx + 1)))
}

fn req_arity(args: &[Value], min: usize, max: usize, name: &str) -> Result<(), ReshError> {
    if args.len() < min || args.len() > max {
        return Err(ReshError::new(format!(
            "{name}: expected {min}..={max} args, got {}",
            args.len()
        )));
    }
    Ok(())
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.saturating_abs();
    b = b.saturating_abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn deterministic_rand_f64(seed_state: &mut u64) -> f64 {
    let mut x = *seed_state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *seed_state = x;
    let mantissa = (x.wrapping_mul(0x2545_F491_4F6C_DD1D)) >> 11;
    (mantissa as f64) / ((1u64 << 53) as f64)
}

pub fn call_algebra_builtin(
    id: BuiltinId,
    args: &[Value],
    heap: &mut Heap,
    rng_state: &mut u64,
    collision: Option<CollisionQuery<'_>>,
) -> Result<Value, ReshError> {
    match id {
        BuiltinId::BitGet => {
            req_arity(args, 2, 2, "bit_get")?;
            let x = req_int(args, 0, "bit_get")?;
            let i = req_int(args, 1, "bit_get")?;
            if !(0..64).contains(&i) {
                return Err(ReshError::new("bit_get: bit index must be in 0..64"));
            }
            Ok(Value::Int(((x as u64) >> (i as u32)) as i64 & 1))
        }
        BuiltinId::BitSet => {
            req_arity(args, 2, 3, "bit_set")?;
            let x = req_int(args, 0, "bit_set")? as u64;
            let i = req_int(args, 1, "bit_set")?;
            if !(0..64).contains(&i) {
                return Err(ReshError::new("bit_set: bit index must be in 0..64"));
            }
            let val = if args.len() == 3 {
                match args[2] {
                    Value::Bool(b) => b,
                    Value::Int(n) => n != 0,
                    _ => return Err(ReshError::new("bit_set: bit value must be bool or int")),
                }
            } else {
                true
            };
            let mask = 1u64 << (i as u32);
            let out = if val { x | mask } else { x & !mask };
            Ok(Value::Int(out as i64))
        }
        BuiltinId::BitClear => {
            req_arity(args, 2, 2, "bit_clear")?;
            let x = req_int(args, 0, "bit_clear")? as u64;
            let i = req_int(args, 1, "bit_clear")?;
            if !(0..64).contains(&i) {
                return Err(ReshError::new("bit_clear: bit index must be in 0..64"));
            }
            Ok(Value::Int((x & !(1u64 << (i as u32))) as i64))
        }
        BuiltinId::BitToggle => {
            req_arity(args, 2, 2, "bit_toggle")?;
            let x = req_int(args, 0, "bit_toggle")? as u64;
            let i = req_int(args, 1, "bit_toggle")?;
            if !(0..64).contains(&i) {
                return Err(ReshError::new("bit_toggle: bit index must be in 0..64"));
            }
            Ok(Value::Int((x ^ (1u64 << (i as u32))) as i64))
        }
        BuiltinId::PopCount => {
            req_arity(args, 1, 1, "popcount")?;
            let x = req_int(args, 0, "popcount")? as u64;
            Ok(Value::Int(x.count_ones() as i64))
        }
        BuiltinId::Clz => {
            req_arity(args, 1, 1, "clz")?;
            let x = req_int(args, 0, "clz")? as u64;
            Ok(Value::Int(x.leading_zeros() as i64))
        }
        BuiltinId::Ctz => {
            req_arity(args, 1, 1, "ctz")?;
            let x = req_int(args, 0, "ctz")? as u64;
            Ok(Value::Int(x.trailing_zeros() as i64))
        }
        BuiltinId::Rotl => {
            req_arity(args, 2, 2, "rotl")?;
            let x = req_int(args, 0, "rotl")? as u64;
            let n = req_int(args, 1, "rotl")?;
            Ok(Value::Int(x.rotate_left(n.rem_euclid(64) as u32) as i64))
        }
        BuiltinId::Rotr => {
            req_arity(args, 2, 2, "rotr")?;
            let x = req_int(args, 0, "rotr")? as u64;
            let n = req_int(args, 1, "rotr")?;
            Ok(Value::Int(x.rotate_right(n.rem_euclid(64) as u32) as i64))
        }
        BuiltinId::Abs => {
            req_arity(args, 1, 1, "abs")?;
            match args[0] {
                Value::Int(n) => n
                    .checked_abs()
                    .map(Value::Int)
                    .ok_or_else(|| ReshError::new("abs: integer overflow")),
                Value::Float(f) => Ok(Value::Float(f.abs())),
                Value::Vec2([x, y]) => Ok(Value::Vec2([x.abs(), y.abs()])),
                _ => Err(ReshError::new("abs: expected number or vec2")),
            }
        }
        BuiltinId::Sign => {
            req_arity(args, 1, 1, "sign")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n.signum())),
                Value::Float(f) => {
                    let s = if f.is_nan() {
                        f64::NAN
                    } else if f > 0.0 {
                        1.0
                    } else if f < 0.0 {
                        -1.0
                    } else {
                        0.0
                    };
                    Ok(Value::Float(s))
                }
                _ => Err(ReshError::new("sign: expected number")),
            }
        }
        BuiltinId::Floor => {
            req_arity(args, 1, 1, "floor")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Float(f) => Ok(Value::Int(f.floor() as i64)),
                Value::Vec2([x, y]) => Ok(Value::Vec2([x.floor(), y.floor()])),
                _ => Err(ReshError::new("floor: expected number or vec2")),
            }
        }
        BuiltinId::Ceil => {
            req_arity(args, 1, 1, "ceil")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Float(f) => Ok(Value::Int(f.ceil() as i64)),
                Value::Vec2([x, y]) => Ok(Value::Vec2([x.ceil(), y.ceil()])),
                _ => Err(ReshError::new("ceil: expected number or vec2")),
            }
        }
        BuiltinId::Round => {
            req_arity(args, 1, 1, "round")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Float(f) => Ok(Value::Int(f.round() as i64)),
                Value::Vec2([x, y]) => Ok(Value::Vec2([x.round(), y.round()])),
                _ => Err(ReshError::new("round: expected number or vec2")),
            }
        }
        BuiltinId::Trunc => {
            req_arity(args, 1, 1, "trunc")?;
            match args[0] {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Float(f) => Ok(Value::Int(f.trunc() as i64)),
                _ => Err(ReshError::new("trunc: expected number")),
            }
        }
        BuiltinId::Fract => {
            req_arity(args, 1, 1, "fract")?;
            let x = req_num(args, 0, "fract")?;
            Ok(Value::Float(x.fract()))
        }
        BuiltinId::Min => {
            if args.is_empty() {
                return Err(ReshError::new("min: expected at least 1 argument"));
            }
            if args.len() == 1
                && let Value::Obj(r) = args[0]
                && let Some(super::gc::HeapObj::List(items)) = heap.get(r)
            {
                return min_max_slice(items, true);
            }
            min_max_slice(args, true)
        }
        BuiltinId::Max => {
            if args.is_empty() {
                return Err(ReshError::new("max: expected at least 1 argument"));
            }
            if args.len() == 1
                && let Value::Obj(r) = args[0]
                && let Some(super::gc::HeapObj::List(items)) = heap.get(r)
            {
                return min_max_slice(items, false);
            }
            min_max_slice(args, false)
        }
        BuiltinId::Clamp => {
            req_arity(args, 3, 3, "clamp")?;
            if let (Value::Int(v), Value::Int(lo), Value::Int(hi)) = (args[0], args[1], args[2]) {
                if lo > hi {
                    return Err(ReshError::new("clamp: min > max"));
                }
                return Ok(Value::Int(v.clamp(lo, hi)));
            }
            let v = req_num(args, 0, "clamp")?;
            let lo = req_num(args, 1, "clamp")?;
            let hi = req_num(args, 2, "clamp")?;
            if lo > hi {
                return Err(ReshError::new("clamp: min > max"));
            }
            Ok(Value::Float(v.clamp(lo, hi)))
        }
        BuiltinId::Lerp | BuiltinId::Mix => {
            req_arity(args, 3, 3, "lerp")?;
            let t = req_num(args, 2, "lerp")?;
            if let (Some(a), Some(b)) = (args[0].as_vec2(), args[1].as_vec2()) {
                return Ok(Value::Vec2([
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                ]));
            }
            let a = req_num(args, 0, "lerp")?;
            let b = req_num(args, 1, "lerp")?;
            Ok(Value::Float(a + (b - a) * t))
        }
        BuiltinId::InvLerp => {
            req_arity(args, 3, 3, "inv_lerp")?;
            let a = req_num(args, 0, "inv_lerp")?;
            let b = req_num(args, 1, "inv_lerp")?;
            let v = req_num(args, 2, "inv_lerp")?;
            if (b - a).abs() <= f64::EPSILON {
                return Err(ReshError::new("inv_lerp: zero interval"));
            }
            Ok(Value::Float((v - a) / (b - a)))
        }
        BuiltinId::Step => {
            req_arity(args, 2, 2, "step")?;
            let edge = req_num(args, 0, "step")?;
            let x = req_num(args, 1, "step")?;
            Ok(Value::Float(if x < edge { 0.0 } else { 1.0 }))
        }
        BuiltinId::SmoothStep => {
            req_arity(args, 3, 3, "smoothstep")?;
            let e0 = req_num(args, 0, "smoothstep")?;
            let e1 = req_num(args, 1, "smoothstep")?;
            let x = req_num(args, 2, "smoothstep")?;
            if (e1 - e0).abs() <= f64::EPSILON {
                return Err(ReshError::new("smoothstep: zero edge interval"));
            }
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            Ok(Value::Float(t * t * (3.0 - 2.0 * t)))
        }
        BuiltinId::Sqrt => unary_float(args, "sqrt", f64::sqrt),
        BuiltinId::Cbrt => unary_float(args, "cbrt", f64::cbrt),
        BuiltinId::Pow => {
            req_arity(args, 2, 2, "pow")?;
            if let (Value::Int(a), Value::Int(b)) = (args[0], args[1])
                && b >= 0
                && let Ok(exp) = u32::try_from(b)
                && let Some(res) = a.checked_pow(exp)
            {
                return Ok(Value::Int(res));
            }
            let a = req_num(args, 0, "pow")?;
            let b = req_num(args, 1, "pow")?;
            Ok(Value::Float(a.powf(b)))
        }
        BuiltinId::Exp => unary_float(args, "exp", f64::exp),
        BuiltinId::Log => unary_float(args, "log", f64::ln),
        BuiltinId::Log2 => unary_float(args, "log2", f64::log2),
        BuiltinId::Log10 => unary_float(args, "log10", f64::log10),
        BuiltinId::Hypot => {
            req_arity(args, 2, 2, "hypot")?;
            let a = req_num(args, 0, "hypot")?;
            let b = req_num(args, 1, "hypot")?;
            Ok(Value::Float(a.hypot(b)))
        }
        BuiltinId::Sin => unary_float(args, "sin", f64::sin),
        BuiltinId::Cos => unary_float(args, "cos", f64::cos),
        BuiltinId::Tan => unary_float(args, "tan", f64::tan),
        BuiltinId::Asin => unary_float(args, "asin", f64::asin),
        BuiltinId::Acos => unary_float(args, "acos", f64::acos),
        BuiltinId::Atan => unary_float(args, "atan", f64::atan),
        BuiltinId::Atan2 => {
            req_arity(args, 2, 2, "atan2")?;
            let y = req_num(args, 0, "atan2")?;
            let x = req_num(args, 1, "atan2")?;
            Ok(Value::Float(y.atan2(x)))
        }
        BuiltinId::Sinh => unary_float(args, "sinh", f64::sinh),
        BuiltinId::Cosh => unary_float(args, "cosh", f64::cosh),
        BuiltinId::Tanh => unary_float(args, "tanh", f64::tanh),
        BuiltinId::Deg => unary_float(args, "deg", f64::to_degrees),
        BuiltinId::Rad => unary_float(args, "rad", f64::to_radians),
        BuiltinId::Rand => {
            req_arity(args, 0, 0, "rand")?;
            Ok(Value::Float(deterministic_rand_f64(rng_state)))
        }
        BuiltinId::RandRange => {
            req_arity(args, 2, 2, "rand_range")?;
            let r = deterministic_rand_f64(rng_state);
            if let (Value::Int(a), Value::Int(b)) = (args[0], args[1]) {
                if a >= b {
                    return Err(ReshError::new("rand_range: min must be < max"));
                }
                let span = (b as i128 - a as i128) as f64;
                return Ok(Value::Int(a + (r * span).floor() as i64));
            }
            let a = req_num(args, 0, "rand_range")?;
            let b = req_num(args, 1, "rand_range")?;
            if a >= b {
                return Err(ReshError::new("rand_range: min must be < max"));
            }
            Ok(Value::Float(a + (b - a) * r))
        }
        BuiltinId::DivMod => {
            req_arity(args, 2, 2, "divmod")?;
            let a = req_int(args, 0, "divmod")?;
            let b = req_int(args, 1, "divmod")?;
            if b == 0 {
                return Err(ReshError::new("divmod: division by zero"));
            }
            let q = a
                .checked_div_euclid(b)
                .ok_or_else(|| ReshError::new("divmod: overflow"))?;
            let r = a.rem_euclid(b);
            let list = heap.alloc_list(vec![Value::Int(q), Value::Int(r)])?;
            Ok(Value::Obj(list))
        }
        BuiltinId::ModEuclid => {
            req_arity(args, 2, 2, "mod_euclid")?;
            if let (Value::Int(a), Value::Int(b)) = (args[0], args[1]) {
                if b == 0 {
                    return Err(ReshError::new("mod_euclid: division by zero"));
                }
                return Ok(Value::Int(a.rem_euclid(b)));
            }
            let a = req_num(args, 0, "mod_euclid")?;
            let b = req_num(args, 1, "mod_euclid")?;
            if b == 0.0 {
                return Err(ReshError::new("mod_euclid: division by zero"));
            }
            Ok(Value::Float(a.rem_euclid(b)))
        }
        BuiltinId::Wrap => {
            req_arity(args, 3, 3, "wrap")?;
            let x = req_num(args, 0, "wrap")?;
            let lo = req_num(args, 1, "wrap")?;
            let hi = req_num(args, 2, "wrap")?;
            let span = hi - lo;
            if span <= 0.0 {
                return Err(ReshError::new("wrap: max must be > min"));
            }
            Ok(Value::Float(lo + (x - lo).rem_euclid(span)))
        }
        BuiltinId::Gcd => {
            req_arity(args, 2, 2, "gcd")?;
            let a = req_int(args, 0, "gcd")?;
            let b = req_int(args, 1, "gcd")?;
            Ok(Value::Int(gcd_i64(a, b)))
        }
        BuiltinId::Lcm => {
            req_arity(args, 2, 2, "lcm")?;
            let a = req_int(args, 0, "lcm")?;
            let b = req_int(args, 1, "lcm")?;
            if a == 0 || b == 0 {
                return Ok(Value::Int(0));
            }
            let g = gcd_i64(a, b) as i128;
            let res = (a.unsigned_abs() as i128 / g) * (b.unsigned_abs() as i128);
            let out = i64::try_from(res).map_err(|_| ReshError::new("lcm: integer overflow"))?;
            Ok(Value::Int(out))
        }
        BuiltinId::ApproxEq => {
            req_arity(args, 2, 3, "approx_eq")?;
            let eps = if args.len() == 3 {
                req_num(args, 2, "approx_eq")?.abs()
            } else {
                1e-6
            };
            if let (Some(a), Some(b)) = (args[0].as_vec2(), args[1].as_vec2()) {
                return Ok(Value::Bool(
                    (a[0] - b[0]).abs() <= eps && (a[1] - b[1]).abs() <= eps,
                ));
            }
            let a = req_num(args, 0, "approx_eq")?;
            let b = req_num(args, 1, "approx_eq")?;
            Ok(Value::Bool((a - b).abs() <= eps))
        }
        BuiltinId::IsNan => {
            req_arity(args, 1, 1, "is_nan")?;
            Ok(Value::Bool(matches!(args[0], Value::Float(f) if f.is_nan())))
        }
        BuiltinId::IsInf => {
            req_arity(args, 1, 1, "is_inf")?;
            Ok(Value::Bool(
                matches!(args[0], Value::Float(f) if f.is_infinite()),
            ))
        }
        BuiltinId::IsFinite => {
            req_arity(args, 1, 1, "is_finite")?;
            let finite = match args[0] {
                Value::Int(_) => true,
                Value::Float(f) => f.is_finite(),
                Value::Vec2([x, y]) => x.is_finite() && y.is_finite(),
                _ => false,
            };
            Ok(Value::Bool(finite))
        }
        BuiltinId::SolveLinear => {
            req_arity(args, 2, 2, "solve_linear")?;
            let a = req_num(args, 0, "solve_linear")?;
            let b = req_num(args, 1, "solve_linear")?;
            let roots = if a.abs() <= 1e-12 {
                Vec::new()
            } else {
                vec![Value::Float(-b / a)]
            };
            Ok(Value::Obj(heap.alloc_list(roots)?))
        }
        BuiltinId::SolveQuadratic => {
            req_arity(args, 3, 3, "solve_quadratic")?;
            let a = req_num(args, 0, "solve_quadratic")?;
            let b = req_num(args, 1, "solve_quadratic")?;
            let c = req_num(args, 2, "solve_quadratic")?;
            let roots = if a.abs() <= 1e-12 {
                if b.abs() <= 1e-12 {
                    Vec::new()
                } else {
                    vec![Value::Float(-c / b)]
                }
            } else {
                let d = b * b - 4.0 * a * c;
                if d < -1e-12 {
                    Vec::new()
                } else if d.abs() <= 1e-12 {
                    vec![Value::Float(-b / (2.0 * a))]
                } else {
                    let s = d.sqrt();
                    let mut x1 = (-b - s) / (2.0 * a);
                    let mut x2 = (-b + s) / (2.0 * a);
                    if x1 > x2 {
                        std::mem::swap(&mut x1, &mut x2);
                    }
                    vec![Value::Float(x1), Value::Float(x2)]
                }
            };
            Ok(Value::Obj(heap.alloc_list(roots)?))
        }
        BuiltinId::Solve2x2 => {
            req_arity(args, 6, 6, "solve_2x2")?;
            let a1 = req_num(args, 0, "solve_2x2")?;
            let b1 = req_num(args, 1, "solve_2x2")?;
            let c1 = req_num(args, 2, "solve_2x2")?;
            let a2 = req_num(args, 3, "solve_2x2")?;
            let b2 = req_num(args, 4, "solve_2x2")?;
            let c2 = req_num(args, 5, "solve_2x2")?;
            let det = a1 * b2 - a2 * b1;
            if det.abs() <= 1e-12 {
                return Ok(Value::Null);
            }
            let x = (c1 * b2 - c2 * b1) / det;
            let y = (a1 * c2 - a2 * c1) / det;
            Ok(Value::Obj(
                heap.alloc_list(vec![Value::Float(x), Value::Float(y)])?,
            ))
        }
        BuiltinId::LineIntersect => {
            req_arity(args, 4, 4, "line_intersect")?;
            let p1 = req_vec2(args, 0, "line_intersect")?;
            let p2 = req_vec2(args, 1, "line_intersect")?;
            let p3 = req_vec2(args, 2, "line_intersect")?;
            let p4 = req_vec2(args, 3, "line_intersect")?;
            let r = [p2[0] - p1[0], p2[1] - p1[1]];
            let s = [p4[0] - p3[0], p4[1] - p3[1]];
            let denom = r[0] * s[1] - r[1] * s[0];
            if denom.abs() <= 1e-12 {
                return Ok(Value::Null);
            }
            let qp = [p3[0] - p1[0], p3[1] - p1[1]];
            let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
            Ok(Value::Vec2([p1[0] + t * r[0], p1[1] + t * r[1]]))
        }
        BuiltinId::MapRange => {
            req_arity(args, 5, 5, "map_range")?;
            let v = req_num(args, 0, "map_range")?;
            let in_min = req_num(args, 1, "map_range")?;
            let in_max = req_num(args, 2, "map_range")?;
            let out_min = req_num(args, 3, "map_range")?;
            let out_max = req_num(args, 4, "map_range")?;
            if (in_max - in_min).abs() <= f64::EPSILON {
                return Err(ReshError::new("map_range: zero input range"));
            }
            let t = (v - in_min) / (in_max - in_min);
            Ok(Value::Float(out_min + (out_max - out_min) * t))
        }
        BuiltinId::Vec2 => {
            req_arity(args, 2, 2, "vec2")?;
            let x = req_num(args, 0, "vec2")?;
            let y = req_num(args, 1, "vec2")?;
            Ok(Value::Vec2([x, y]))
        }
        BuiltinId::Dot => {
            req_arity(args, 2, 2, "dot")?;
            let a = req_vec2(args, 0, "dot")?;
            let b = req_vec2(args, 1, "dot")?;
            Ok(Value::Float(a[0] * b[0] + a[1] * b[1]))
        }
        BuiltinId::Cross => {
            req_arity(args, 2, 2, "cross")?;
            let a = req_vec2(args, 0, "cross")?;
            let b = req_vec2(args, 1, "cross")?;
            Ok(Value::Float(a[0] * b[1] - a[1] * b[0]))
        }
        BuiltinId::Perp => {
            req_arity(args, 1, 1, "perp")?;
            let v = req_vec2(args, 0, "perp")?;
            Ok(Value::Vec2([-v[1], v[0]]))
        }
        BuiltinId::Length => {
            req_arity(args, 1, 1, "length")?;
            let v = req_vec2(args, 0, "length")?;
            Ok(Value::Float(v[0].hypot(v[1])))
        }
        BuiltinId::LengthSq => {
            req_arity(args, 1, 1, "length_sq")?;
            let v = req_vec2(args, 0, "length_sq")?;
            Ok(Value::Float(v[0] * v[0] + v[1] * v[1]))
        }
        BuiltinId::Normalize => {
            req_arity(args, 1, 1, "normalize")?;
            let v = req_vec2(args, 0, "normalize")?;
            let len = v[0].hypot(v[1]);
            if len <= 1e-12 {
                Ok(Value::Vec2([0.0, 0.0]))
            } else {
                Ok(Value::Vec2([v[0] / len, v[1] / len]))
            }
        }
        BuiltinId::ClampLen => {
            req_arity(args, 2, 2, "clamp_len")?;
            let v = req_vec2(args, 0, "clamp_len")?;
            let max_len = req_num(args, 1, "clamp_len")?.max(0.0);
            let len = v[0].hypot(v[1]);
            if len > max_len && len > 1e-12 {
                let s = max_len / len;
                Ok(Value::Vec2([v[0] * s, v[1] * s]))
            } else {
                Ok(Value::Vec2(v))
            }
        }
        BuiltinId::Distance => {
            req_arity(args, 2, 2, "distance")?;
            let a = req_vec2(args, 0, "distance")?;
            let b = req_vec2(args, 1, "distance")?;
            Ok(Value::Float((b[0] - a[0]).hypot(b[1] - a[1])))
        }
        BuiltinId::DistToSegment => {
            req_arity(args, 3, 3, "dist_to_segment")?;
            let p = req_vec2(args, 0, "dist_to_segment")?;
            let a = req_vec2(args, 1, "dist_to_segment")?;
            let b = req_vec2(args, 2, "dist_to_segment")?;
            let ab = [b[0] - a[0], b[1] - a[1]];
            let ap = [p[0] - a[0], p[1] - a[1]];
            let len_sq = ab[0] * ab[0] + ab[1] * ab[1];
            let t = if len_sq <= 1e-12 {
                0.0
            } else {
                ((ap[0] * ab[0] + ap[1] * ab[1]) / len_sq).clamp(0.0, 1.0)
            };
            let proj = [a[0] + t * ab[0], a[1] + t * ab[1]];
            Ok(Value::Float((p[0] - proj[0]).hypot(p[1] - proj[1])))
        }
        BuiltinId::Angle => {
            req_arity(args, 1, 1, "angle")?;
            let v = req_vec2(args, 0, "angle")?;
            Ok(Value::Float(v[1].atan2(v[0])))
        }
        BuiltinId::AngleBetween => {
            req_arity(args, 2, 2, "angle_between")?;
            let a = req_vec2(args, 0, "angle_between")?;
            let b = req_vec2(args, 1, "angle_between")?;
            let cross = a[0] * b[1] - a[1] * b[0];
            let dot = a[0] * b[0] + a[1] * b[1];
            Ok(Value::Float(cross.atan2(dot)))
        }
        BuiltinId::FromAngle => {
            req_arity(args, 1, 1, "from_angle")?;
            let rad = req_num(args, 0, "from_angle")?;
            Ok(Value::Vec2([rad.cos(), rad.sin()]))
        }
        BuiltinId::Rotate => {
            req_arity(args, 2, 2, "rotate")?;
            let v = req_vec2(args, 0, "rotate")?;
            let rad = req_num(args, 1, "rotate")?;
            let (s, c) = rad.sin_cos();
            Ok(Value::Vec2([v[0] * c - v[1] * s, v[0] * s + v[1] * c]))
        }
        BuiltinId::Proj => {
            req_arity(args, 2, 2, "proj")?;
            let a = req_vec2(args, 0, "proj")?;
            let b = req_vec2(args, 1, "proj")?;
            let denom = b[0] * b[0] + b[1] * b[1];
            if denom <= 1e-12 {
                Ok(Value::Vec2([0.0, 0.0]))
            } else {
                let s = (a[0] * b[0] + a[1] * b[1]) / denom;
                Ok(Value::Vec2([b[0] * s, b[1] * s]))
            }
        }
        BuiltinId::Reflect => {
            req_arity(args, 2, 2, "reflect")?;
            let v = req_vec2(args, 0, "reflect")?;
            let n = req_vec2(args, 1, "reflect")?;
            let n_len = n[0].hypot(n[1]);
            if n_len <= 1e-12 {
                return Ok(Value::Vec2(v));
            }
            let un = [n[0] / n_len, n[1] / n_len];
            let d = 2.0 * (v[0] * un[0] + v[1] * un[1]);
            Ok(Value::Vec2([v[0] - d * un[0], v[1] - d * un[1]]))
        }
        BuiltinId::PredictGravity => {
            req_arity(args, 4, 4, "predict_gravity")?;
            let mut pos = req_vec2(args, 0, "predict_gravity")?;
            let mut vel = req_vec2(args, 1, "predict_gravity")?;
            let gravity = req_num(args, 2, "predict_gravity")?;
            let ticks = req_int(args, 3, "predict_gravity")?.clamp(0, 10_000);
            for _ in 0..ticks {
                vel[1] += gravity;
                pos[0] += vel[0];
                pos[1] += vel[1];
            }
            Ok(Value::Vec2(pos))
        }
        BuiltinId::RayTileHit => {
            req_arity(args, 3, 3, "ray_tile_hit")?;
            let from = req_vec2(args, 0, "ray_tile_hit")?;
            let dir = req_vec2(args, 1, "ray_tile_hit")?;
            let max_dist = req_num(args, 2, "ray_tile_hit")?.max(0.0);
            let Some(col) = collision else {
                return Ok(Value::Null);
            };
            let len = dir[0].hypot(dir[1]);
            if len <= 1e-12 {
                return Ok(Value::Null);
            }
            let step = 4.0;
            let dx = dir[0] / len * step;
            let dy = dir[1] / len * step;
            let steps = (max_dist / step).ceil() as usize;
            let mut cur = from;
            for _ in 0..=steps {
                let tx = (cur[0] / 32.0).floor() as i32;
                let ty = (cur[1] / 32.0).floor() as i32;
                if tx < 0 || ty < 0 || tx >= col.width || ty >= col.height {
                    return Ok(Value::Vec2(cur));
                }
                if (col.is_solid_tile)(tx, ty) {
                    return Ok(Value::Vec2(cur));
                }
                cur[0] += dx;
                cur[1] += dy;
            }
            Ok(Value::Null)
        }
        _ => Err(ReshError::new("internal: non-algebra builtin routed to algebra")),
    }
}

fn unary_float(args: &[Value], name: &str, f: fn(f64) -> f64) -> Result<Value, ReshError> {
    req_arity(args, 1, 1, name)?;
    let x = req_num(args, 0, name)?;
    Ok(Value::Float(f(x)))
}

fn min_max_slice(items: &[Value], is_min: bool) -> Result<Value, ReshError> {
    if items.is_empty() {
        return Err(ReshError::new("min/max: empty list"));
    }
    let mut best = items[0];
    for &item in &items[1..] {
        let ord = compare_numeric_or_str(item, best)?;
        let take = if is_min { ord.is_lt() } else { ord.is_gt() };
        if take {
            best = item;
        }
    }
    Ok(best)
}

fn compare_numeric_or_str(a: Value, b: Value) -> Result<std::cmp::Ordering, ReshError> {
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
        _ => Err(ReshError::new("min/max: values must be numbers")),
    }
}
