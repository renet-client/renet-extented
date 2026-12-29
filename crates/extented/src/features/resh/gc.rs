//! Arena-backed Mark-Sweep garbage collector for ReShell heap objects.

use std::collections::HashMap;

use super::value::{GcRef, ObjClosure, ReshError, UpvalueState, Value};

pub const DEFAULT_INITIAL_GC_BYTES: usize = 256 * 1024;
pub const MAX_SANDBOX_HEAP_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug)]
pub enum HeapObj {
    String(String),
    List(Vec<Value>),
    Map(HashMap<String, Value>),
    Closure(ObjClosure),
    Upvalue(UpvalueState),
}

struct HeapSlot {
    marked: bool,
    bytes: usize,
    obj: HeapObj,
}

/// Manages all heap-allocated objects in a safe Rust arena with cycle-collecting Mark-Sweep GC.
pub struct Heap {
    slots: Vec<Option<HeapSlot>>,
    free_list: Vec<u32>,
    interned: HashMap<String, GcRef>,
    bytes_allocated: usize,
    next_gc: usize,
    max_bytes: usize,
    gc_requested: bool,
    live_objects: usize,
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

impl Heap {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_list: Vec::new(),
            interned: HashMap::new(),
            bytes_allocated: 0,
            next_gc: DEFAULT_INITIAL_GC_BYTES,
            max_bytes: MAX_SANDBOX_HEAP_BYTES,
            gc_requested: false,
            live_objects: 0,
        }
    }

    pub fn bytes_allocated(&self) -> usize {
        self.bytes_allocated
    }

    pub fn next_gc(&self) -> usize {
        self.next_gc
    }

    pub fn live_objects(&self) -> usize {
        self.live_objects
    }

    pub fn gc_requested(&self) -> bool {
        self.gc_requested
    }

    pub fn set_max_bytes(&mut self, max_bytes: usize) {
        self.max_bytes = max_bytes.max(16 * 1024);
    }

    fn estimate_bytes(obj: &HeapObj) -> usize {
        match obj {
            HeapObj::String(s) => 32 + s.capacity(),
            HeapObj::List(v) => 32 + v.capacity() * std::mem::size_of::<Value>(),
            HeapObj::Map(m) => {
                48 + m.len() * (32 + std::mem::size_of::<Value>())
            }
            HeapObj::Closure(c) => 32 + c.upvalues.capacity() * std::mem::size_of::<GcRef>(),
            HeapObj::Upvalue(_) => 24,
        }
    }

    fn alloc_raw(&mut self, obj: HeapObj) -> Result<GcRef, ReshError> {
        let bytes = Self::estimate_bytes(&obj);
        if self.bytes_allocated.saturating_add(bytes) > self.max_bytes {
            return Err(ReshError::new(format!(
                "ReShell heap limit exceeded ({} / {} bytes)",
                self.bytes_allocated + bytes,
                self.max_bytes
            )));
        }
        self.bytes_allocated += bytes;
        self.live_objects += 1;
        if self.bytes_allocated >= self.next_gc {
            self.gc_requested = true;
        }
        let slot = HeapSlot {
            marked: false,
            bytes,
            obj,
        };
        if let Some(idx) = self.free_list.pop() {
            self.slots[idx as usize] = Some(slot);
            Ok(GcRef(idx))
        } else {
            let idx = u32::try_from(self.slots.len())
                .map_err(|_| ReshError::new("ReShell heap object index overflow"))?;
            self.slots.push(Some(slot));
            Ok(GcRef(idx))
        }
    }

    pub fn alloc_string(&mut self, s: impl Into<String>) -> Result<GcRef, ReshError> {
        let s = s.into();
        if s.len() <= 64
            && let Some(&existing) = self.interned.get(&s)
            && self.slots.get(existing.0 as usize).is_some_and(Option::is_some)
        {
            return Ok(existing);
        }
        let intern_key = (s.len() <= 64).then(|| s.clone());
        let r = self.alloc_raw(HeapObj::String(s))?;
        if let Some(key) = intern_key {
            self.interned.insert(key, r);
        }
        Ok(r)
    }

    pub fn alloc_list(&mut self, items: Vec<Value>) -> Result<GcRef, ReshError> {
        self.alloc_raw(HeapObj::List(items))
    }

    pub fn alloc_map(&mut self, map: HashMap<String, Value>) -> Result<GcRef, ReshError> {
        self.alloc_raw(HeapObj::Map(map))
    }

    pub fn alloc_closure(&mut self, closure: ObjClosure) -> Result<GcRef, ReshError> {
        self.alloc_raw(HeapObj::Closure(closure))
    }

    pub fn alloc_upvalue(&mut self, state: UpvalueState) -> Result<GcRef, ReshError> {
        self.alloc_raw(HeapObj::Upvalue(state))
    }

    pub fn get(&self, r: GcRef) -> Option<&HeapObj> {
        self.slots
            .get(r.0 as usize)
            .and_then(|s| s.as_ref())
            .map(|s| &s.obj)
    }

    pub fn get_mut(&mut self, r: GcRef) -> Option<&mut HeapObj> {
        self.slots
            .get_mut(r.0 as usize)
            .and_then(|s| s.as_mut())
            .map(|s| &mut s.obj)
    }

    pub fn sync_size(&mut self, r: GcRef) {
        let Some(slot) = self.slots.get_mut(r.0 as usize).and_then(|s| s.as_mut()) else {
            return;
        };
        let new_bytes = Self::estimate_bytes(&slot.obj);
        self.bytes_allocated = self.bytes_allocated.saturating_sub(slot.bytes) + new_bytes;
        slot.bytes = new_bytes;
        if self.bytes_allocated >= self.next_gc {
            self.gc_requested = true;
        }
    }

    pub fn as_str(&self, r: GcRef) -> Option<&str> {
        match self.get(r) {
            Some(HeapObj::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn is_truthy(&self, r: GcRef) -> bool {
        match self.get(r) {
            Some(HeapObj::String(s)) => !s.is_empty(),
            Some(HeapObj::List(v)) => !v.is_empty(),
            Some(HeapObj::Map(m)) => !m.is_empty(),
            Some(HeapObj::Closure(_)) | Some(HeapObj::Upvalue(_)) => true,
            None => false,
        }
    }

    pub fn deep_eq(&self, a: Value, b: Value) -> bool {
        let mut visited = Vec::new();
        self.deep_eq_inner(a, b, &mut visited)
    }

    fn deep_eq_inner(&self, a: Value, b: Value, visited: &mut Vec<(GcRef, GcRef)>) -> bool {
        match (a, b) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Int(x), Value::Float(y)) => (x as f64) == y,
            (Value::Float(x), Value::Int(y)) => x == (y as f64),
            (Value::Vec2(x), Value::Vec2(y)) => x == y,
            (Value::HostProxy(x), Value::HostProxy(y)) => x == y,
            (Value::Builtin(x), Value::Builtin(y)) => x == y,
            (Value::Obj(ra), Value::Obj(rb)) => {
                if ra == rb {
                    return true;
                }
                if visited.contains(&(ra, rb)) {
                    return true;
                }
                match (self.get(ra), self.get(rb)) {
                    (Some(HeapObj::String(sa)), Some(HeapObj::String(sb))) => sa == sb,
                    (Some(HeapObj::List(la)), Some(HeapObj::List(lb))) => {
                        if la.len() != lb.len() {
                            return false;
                        }
                        visited.push((ra, rb));
                        let eq = la
                            .iter()
                            .zip(lb.iter())
                            .all(|(&x, &y)| self.deep_eq_inner(x, y, visited));
                        visited.pop();
                        eq
                    }
                    (Some(HeapObj::Map(ma)), Some(HeapObj::Map(mb))) => {
                        if ma.len() != mb.len() {
                            return false;
                        }
                        visited.push((ra, rb));
                        let eq = ma.iter().all(|(k, &va)| {
                            mb.get(k)
                                .is_some_and(|&vb| self.deep_eq_inner(va, vb, visited))
                        });
                        visited.pop();
                        eq
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    pub fn format_value(&self, val: Value) -> String {
        let mut visited = Vec::new();
        self.format_value_inner(val, false, &mut visited)
    }

    pub fn format_repr(&self, val: Value) -> String {
        let mut visited = Vec::new();
        self.format_value_inner(val, true, &mut visited)
    }

    fn format_value_inner(
        &self,
        val: Value,
        quote_strings: bool,
        visited: &mut Vec<GcRef>,
    ) -> String {
        match val {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => {
                if f.is_nan() {
                    "NAN".to_string()
                } else if f.is_infinite() {
                    if f.is_sign_positive() {
                        "INF".to_string()
                    } else {
                        "-INF".to_string()
                    }
                } else {
                    let mut s = format!("{f}");
                    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                        s.push_str(".0");
                    }
                    s
                }
            }
            Value::Vec2([x, y]) => format!("vec2({x}, {y})"),
            Value::HostProxy(p) => format!("<proxy:{p:?}>"),
            Value::Builtin(b) => format!("<builtin:{b:?}>"),
            Value::Obj(r) => match self.get(r) {
                Some(HeapObj::String(s)) => {
                    if quote_strings {
                        format!("{s:?}")
                    } else {
                        s.clone()
                    }
                }
                Some(HeapObj::List(items)) => {
                    if visited.contains(&r) {
                        return "[...]".to_string();
                    }
                    visited.push(r);
                    let parts: Vec<String> = items
                        .iter()
                        .map(|&v| self.format_value_inner(v, true, visited))
                        .collect();
                    visited.pop();
                    format!("[{}]", parts.join(", "))
                }
                Some(HeapObj::Map(map)) => {
                    if visited.contains(&r) {
                        return "#{...}".to_string();
                    }
                    visited.push(r);
                    let mut keys: Vec<&String> = map.keys().collect();
                    keys.sort();
                    let parts: Vec<String> = keys
                        .into_iter()
                        .map(|k| {
                            let v = map[k];
                            format!("{k}: {}", self.format_value_inner(v, true, visited))
                        })
                        .collect();
                    visited.pop();
                    format!("#{{ {} }}", parts.join(", "))
                }
                Some(HeapObj::Closure(c)) => format!("<define:{}>", c.proto.name),
                Some(HeapObj::Upvalue(_)) => "<upvalue>".to_string(),
                None => "<freed>".to_string(),
            },
        }
    }

    /// Runs an iterative tricolor mark-sweep cycle from all reachable root values and references.
    pub fn collect(&mut self, root_values: &[Value], root_refs: &[GcRef]) -> usize {
        self.gc_requested = false;
        let mut gray: Vec<GcRef> = Vec::with_capacity(root_values.len() + root_refs.len());

        for &v in root_values {
            if let Value::Obj(r) = v {
                gray.push(r);
            }
        }
        gray.extend_from_slice(root_refs);

        while let Some(r) = gray.pop() {
            let Some(Some(slot)) = self.slots.get_mut(r.0 as usize) else {
                continue;
            };
            if slot.marked {
                continue;
            }
            slot.marked = true;
            match &slot.obj {
                HeapObj::String(_) => {}
                HeapObj::List(items) => {
                    for &item in items {
                        if let Value::Obj(child) = item {
                            gray.push(child);
                        }
                    }
                }
                HeapObj::Map(map) => {
                    for &item in map.values() {
                        if let Value::Obj(child) = item {
                            gray.push(child);
                        }
                    }
                }
                HeapObj::Closure(c) => {
                    gray.extend_from_slice(&c.upvalues);
                }
                HeapObj::Upvalue(UpvalueState::Closed(v)) => {
                    if let Value::Obj(child) = *v {
                        gray.push(child);
                    }
                }
                HeapObj::Upvalue(UpvalueState::Open { .. }) => {}
            }
        }

        self.interned.retain(|_, &mut r| {
            self.slots
                .get(r.0 as usize)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| s.marked)
        });

        let mut freed = 0usize;
        for (idx, slot_opt) in self.slots.iter_mut().enumerate() {
            let Some(slot) = slot_opt else {
                continue;
            };
            if slot.marked {
                slot.marked = false;
            } else {
                self.bytes_allocated = self.bytes_allocated.saturating_sub(slot.bytes);
                self.live_objects = self.live_objects.saturating_sub(1);
                *slot_opt = None;
                self.free_list.push(idx as u32);
                freed += 1;
            }
        }

        self.next_gc = (self.bytes_allocated.saturating_mul(2))
            .max(DEFAULT_INITIAL_GC_BYTES)
            .min(self.max_bytes);
        freed
    }
}
