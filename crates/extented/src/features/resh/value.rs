//! Core value model, runtime error type, and host proxy descriptors for ReShell.

use std::fmt;
use std::rc::Rc;

use crate::features::resh::bytecode::FunctionProto;

/// Arena handle to a GC-managed heap object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GcRef(pub u32);

/// Identifies a lazy read/write bridge object exposed to ReShell scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostProxy {
    SelfPlayer,
    DummyPlayer,
    Players,
    PlayerById(i32),
    Spec,
    Cam,
    Server,
    Mode,
    Tuning(Option<u8>),
    Vote,
    Map,
    Net,
    Client,
}

/// Identifies a built-in native function callable directly from VM bytecode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuiltinId {
    // Type introspection and conversions
    TypeOf,
    IsNull,
    IsBool,
    IsInt,
    IsFloat,
    IsNum,
    IsStr,
    IsVec2,
    IsList,
    IsMap,
    IsFn,
    ToInt,
    ToFloat,
    ToBool,
    ToStr,
    ParseInt,
    ParseFloat,
    Hex,
    Bin,
    Oct,
    Fixed,
    Len,
    Range,
    WrappingAdd,
    WrappingSub,
    WrappingMul,

    // Bitwise helpers
    BitGet,
    BitSet,
    BitClear,
    BitToggle,
    PopCount,
    Clz,
    Ctz,
    Rotl,
    Rotr,

    // Scalar math and algebra
    Abs,
    Sign,
    Floor,
    Ceil,
    Round,
    Trunc,
    Fract,
    Min,
    Max,
    Clamp,
    Lerp,
    Mix,
    InvLerp,
    Step,
    SmoothStep,
    Sqrt,
    Cbrt,
    Pow,
    Exp,
    Log,
    Log2,
    Log10,
    Hypot,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    Deg,
    Rad,
    Rand,
    RandRange,
    DivMod,
    ModEuclid,
    Wrap,
    Gcd,
    Lcm,
    ApproxEq,
    IsNan,
    IsInf,
    IsFinite,
    SolveLinear,
    SolveQuadratic,
    Solve2x2,
    LineIntersect,
    MapRange,

    // Vector2 algebra and game geometry
    Vec2,
    Dot,
    Cross,
    Perp,
    Length,
    LengthSq,
    Normalize,
    ClampLen,
    Distance,
    DistToSegment,
    Angle,
    AngleBetween,
    FromAngle,
    Rotate,
    Proj,
    Reflect,
    PredictGravity,
    RayTileHit,

    // Runtime, scheduler, events, and processes
    WaitMs,
    WaitTicks,
    After,
    Every,
    Cancel,
    On,
    Off,
    Run,
    RunAsync,
    Print,
}

/// Inline or GC-managed runtime value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Vec2([f64; 2]),
    HostProxy(HostProxy),
    Builtin(BuiltinId),
    Obj(GcRef),
}

impl Value {
    pub fn as_bool_truthy(self, heap: &crate::features::resh::gc::Heap) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => b,
            Value::Int(n) => n != 0,
            Value::Float(f) => f != 0.0 && !f.is_nan(),
            Value::Vec2([x, y]) => x != 0.0 || y != 0.0,
            Value::HostProxy(_) | Value::Builtin(_) => true,
            Value::Obj(r) => heap.is_truthy(r),
        }
    }

    pub fn as_f64(self) -> Option<f64> {
        match self {
            Value::Int(n) => Some(n as f64),
            Value::Float(f) => Some(f),
            _ => None,
        }
    }

    pub fn as_i64(self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(n),
            _ => None,
        }
    }

    pub fn as_vec2(self) -> Option<[f64; 2]> {
        match self {
            Value::Vec2(v) => Some(v),
            _ => None,
        }
    }
}

/// Runtime or compile-time error in ReShell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReshError {
    pub message: String,
    pub line: u32,
    pub col: u32,
}

impl ReshError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            line: 0,
            col: 0,
        }
    }

    pub fn at(message: impl Into<String>, line: u32, col: u32) -> Self {
        Self {
            message: message.into(),
            line,
            col,
        }
    }
}

impl fmt::Display for ReshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "{}:{}: {}", self.line, self.col, self.message)
        } else {
            write!(f, "{}", self.message)
        }
    }
}

/// Upvalue storage state inside the GC heap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UpvalueState {
    Open { fiber_id: u64, stack_idx: usize },
    Closed(Value),
}

/// Closure instance pairing a compiled function prototype with captured upvalues.
#[derive(Clone, Debug)]
pub struct ObjClosure {
    pub proto: Rc<FunctionProto>,
    pub upvalues: Vec<GcRef>,
}
