//! Stack-based bytecode VM for ReShell with fibers, upvalues, `try/catch`, and frame budgets.

use std::collections::HashMap;
use std::rc::Rc;

use super::algebra::call_algebra_builtin;
use super::bytecode::{ConstVal, FunctionProto, Op};
use super::gc::{Heap, HeapObj};
use super::process::{parse_run_args, spawn_async, execute_sync};
use super::scheduler::{
    CallFrame, EventSubscription, Fiber, MAX_ACTIVE_FIBERS, MAX_EVENT_SUBS, MAX_TIMERS,
    Scheduler, TimerTask, TryHandler, WaitCondition,
};
use super::shell::{
    ChainLink, ShellChunk, apply_stream_filter, parse_shell_chains, split_raw_vs_interp_chunks,
    split_shell_words,
};
use super::state_bridge::{
    ReShellHost, call_proxy_method, get_proxy_prop, resolve_root_proxy, with_collision_query,
};
use super::types::{
    call_type_builtin, call_value_method, compare_values, format_with_spec, resolve_index,
    resolve_slice_bounds,
};
use super::value::{BuiltinId, GcRef, ObjClosure, ReshError, UpvalueState, Value};

const MAX_CALL_FRAMES: usize = 64;

#[derive(Clone, Debug)]
pub struct DefineEntry {
    pub closure: GcRef,
    pub is_stroke: bool,
}

pub struct VmEnv<'a> {
    pub heap: &'a mut Heap,
    pub scheduler: &'a mut Scheduler,
    pub public_vars: &'a mut HashMap<String, Value>,
    pub defines: &'a mut HashMap<String, DefineEntry>,
    pub last_status: &'a mut i32,
    pub rng_state: &'a mut u64,
    pub script_args: &'a [String],
    pub stroke_val: bool,
    pub active_locals: Vec<(String, Value)>,
    pub host: &'a mut dyn ReShellHost,
    pub run_script_cb: &'a mut dyn FnMut(&mut dyn ReShellHost, &str, &[String]) -> Result<Value, ReshError>,
}

pub enum StepOutcome {
    Finished(Value),
    Yielded(WaitCondition),
}

pub fn new_fiber_for_closure(
    id: u64,
    name: String,
    closure: GcRef,
    args: &[Value],
    heap: &mut Heap,
) -> Result<Fiber, ReshError> {
    let mut fiber = Fiber {
        id,
        name,
        wait: WaitCondition::Ready,
        stack: Vec::with_capacity(32),
        frames: Vec::new(),
        open_upvalues: Vec::new(),
    };
    fiber.stack.push(Value::Obj(closure));
    fiber.stack.extend_from_slice(args);
    push_closure_frame(&mut fiber, closure, args.len(), heap)?;
    Ok(fiber)
}

fn push_closure_frame(
    fiber: &mut Fiber,
    closure_ref: GcRef,
    argc: usize,
    heap: &mut Heap,
) -> Result<(), ReshError> {
    if fiber.frames.len() >= MAX_CALL_FRAMES {
        return Err(ReshError::new("call stack overflow (max depth 64)"));
    }
    let proto = match heap.get(closure_ref) {
        Some(HeapObj::Closure(c)) => c.proto.clone(),
        _ => return Err(ReshError::new("attempted to call non-closure")),
    };
    let stack_base = fiber.stack.len() - argc;
    let min_arity = proto.min_arity as usize;
    let arity = proto.arity as usize;
    if argc < min_arity {
        return Err(ReshError::new(format!(
            "{}: expected at least {min_arity} args, got {argc}",
            proto.name
        )));
    }
    if !proto.has_rest && argc > arity {
        return Err(ReshError::new(format!(
            "{}: expected at most {arity} args, got {argc}",
            proto.name
        )));
    }

    if proto.has_rest {
        let fixed = arity.saturating_sub(1);
        let rest_vals = if argc > fixed {
            fiber.stack[stack_base + fixed..].to_vec()
        } else {
            Vec::new()
        };
        fiber.stack.truncate(stack_base + fixed);
        let rest_list = heap.alloc_list(rest_vals)?;
        fiber.stack.push(Value::Obj(rest_list));
    } else {
        while fiber.stack.len() < stack_base + arity {
            fiber.stack.push(Value::Null);
        }
    }

    let needed = stack_base + (proto.local_count as usize).max(arity);
    if fiber.stack.len() < needed {
        fiber.stack.resize(needed, Value::Null);
    }

    fiber.frames.push(CallFrame {
        closure: closure_ref,
        ip: 0,
        stack_base,
        try_handlers: Vec::new(),
    });
    Ok(())
}

pub fn run_fiber_steps(
    fiber: &mut Fiber,
    budget: usize,
    env: &mut VmEnv<'_>,
) -> Result<StepOutcome, ReshError> {
    let mut ops_left = budget.max(1);

    loop {
        if ops_left == 0 {
            return Err(ReshError::new(
                "ReShell watchdog: frame instruction budget exceeded",
            ));
        }
        ops_left -= 1;

        let Some(frame) = fiber.frames.last() else {
            let ret = fiber.stack.pop().unwrap_or(Value::Null);
            return Ok(StepOutcome::Finished(ret));
        };
        let closure_ref = frame.closure;
        let ip = frame.ip;
        let stack_base = frame.stack_base;
        let proto = match env.heap.get(closure_ref) {
            Some(HeapObj::Closure(c)) => c.proto.clone(),
            _ => return Err(ReshError::new("corrupted closure frame")),
        };

        if ip >= proto.code.len() {
            close_upvalues_from(fiber, stack_base, env.heap);
            fiber.frames.pop();
            fiber.stack.truncate(stack_base);
            if fiber.frames.is_empty() {
                return Ok(StepOutcome::Finished(Value::Null));
            }
            fiber.stack.push(Value::Null);
            continue;
        }

        let op_byte = proto.code[ip];
        let op = Op::from_u8(op_byte)
            .ok_or_else(|| ReshError::new(format!("invalid bytecode opcode {op_byte}")))?;

        match step_op(fiber, &proto, closure_ref, stack_base, op, env) {
            Ok(Some(wait)) => {
                fiber.wait = wait.clone();
                return Ok(StepOutcome::Yielded(wait));
            }
            Ok(None) => {}
            Err(mut err) => {
                if err.line == 0 {
                    let (l, c) = proto.loc_at(ip);
                    err.line = l;
                    err.col = c;
                }
                if !unwind_to_catch(fiber, &err.message, env.heap)? {
                    return Err(err);
                }
            }
        }
    }
}

fn unwind_to_catch(fiber: &mut Fiber, msg: &str, heap: &mut Heap) -> Result<bool, ReshError> {
    while !fiber.frames.is_empty() {
        let popped = fiber.frames.last_mut().unwrap().try_handlers.pop();
        if let Some(handler) = popped {
            close_upvalues_from(fiber, handler.stack_len, heap);
            fiber.stack.truncate(handler.stack_len);
            let err_str = heap.alloc_string(msg)?;
            fiber.stack.push(Value::Obj(err_str));
            fiber.frames.last_mut().unwrap().ip = handler.catch_ip;
            return Ok(true);
        }
        let base = fiber.frames.last().unwrap().stack_base;
        close_upvalues_from(fiber, base, heap);
        fiber.frames.pop();
        fiber.stack.truncate(base);
    }
    Ok(false)
}

fn read_u16_at(code: &[u8], ip: usize) -> Result<u16, ReshError> {
    let bytes = code
        .get(ip..ip + 2)
        .ok_or_else(|| ReshError::new("unexpected end of bytecode"))?;
    Ok(u16::from_le_bytes(bytes.try_into().unwrap()))
}

fn read_i32_at(code: &[u8], ip: usize) -> Result<i32, ReshError> {
    let bytes = code
        .get(ip..ip + 4)
        .ok_or_else(|| ReshError::new("unexpected end of bytecode"))?;
    Ok(i32::from_le_bytes(bytes.try_into().unwrap()))
}

fn read_const_str(proto: &FunctionProto, idx: u16) -> Result<&str, ReshError> {
    match proto.constants.get(idx as usize) {
        Some(ConstVal::Str(s)) => Ok(s.as_str()),
        _ => Err(ReshError::new("expected string constant")),
    }
}

fn step_op(
    fiber: &mut Fiber,
    proto: &Rc<FunctionProto>,
    closure_ref: GcRef,
    stack_base: usize,
    op: Op,
    env: &mut VmEnv<'_>,
) -> Result<Option<WaitCondition>, ReshError> {
    let mut ip = fiber.frames.last().unwrap().ip + 1;
    let code = &proto.code;

    match op {
        Op::Const => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let val = const_to_value(
                proto
                    .constants
                    .get(idx as usize)
                    .ok_or_else(|| ReshError::new("bad const idx"))?,
                env.heap,
            )?;
            fiber.stack.push(val);
        }
        Op::Null => fiber.stack.push(Value::Null),
        Op::True => fiber.stack.push(Value::Bool(true)),
        Op::False => fiber.stack.push(Value::Bool(false)),
        Op::Pop => {
            fiber.stack.pop();
        }
        Op::Dup => {
            let top = *fiber
                .stack
                .last()
                .ok_or_else(|| ReshError::new("stack underflow on dup"))?;
            fiber.stack.push(top);
        }
        Op::GetLocal => {
            let slot = read_u16_at(code, ip)? as usize;
            ip += 2;
            let val = fiber.stack[stack_base + slot];
            fiber.stack.push(val);
        }
        Op::SetLocal => {
            let slot = read_u16_at(code, ip)? as usize;
            ip += 2;
            let val = *fiber.stack.last().unwrap();
            fiber.stack[stack_base + slot] = val;
        }
        Op::GetUpval => {
            let uv_idx = read_u16_at(code, ip)? as usize;
            ip += 2;
            let uv_ref = match env.heap.get(closure_ref) {
                Some(HeapObj::Closure(c)) => c.upvalues[uv_idx],
                _ => return Err(ReshError::new("invalid closure")),
            };
            let val = read_upvalue(uv_ref, fiber, env.heap)?;
            fiber.stack.push(val);
        }
        Op::SetUpval => {
            let uv_idx = read_u16_at(code, ip)? as usize;
            ip += 2;
            let val = *fiber.stack.last().unwrap();
            let uv_ref = match env.heap.get(closure_ref) {
                Some(HeapObj::Closure(c)) => c.upvalues[uv_idx],
                _ => return Err(ReshError::new("invalid closure")),
            };
            write_upvalue(uv_ref, val, fiber, env.heap)?;
        }
        Op::CloseUpvalue => {
            let slot = read_u16_at(code, ip)? as usize;
            ip += 2;
            close_upvalues_from(fiber, stack_base + slot, env.heap);
        }
        Op::GetGlobal => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, idx)?;
            let val = resolve_global(name, env)?;
            fiber.stack.push(val);
        }
        Op::SetGlobal => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, idx)?.to_owned();
            let val = *fiber.stack.last().unwrap();
            if env.public_vars.contains_key(&name) {
                env.public_vars.insert(name, val);
            } else {
                env.public_vars.insert(name, val);
            }
        }
        Op::DefPublic => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, idx)?.to_owned();
            let val = fiber.stack.pop().unwrap_or(Value::Null);
            env.public_vars.insert(name, val);
        }
        Op::DefDefine => {
            let name_c = read_u16_at(code, ip)?;
            ip += 2;
            let is_stroke = code.get(ip).copied().unwrap_or(0) != 0;
            ip += 1;
            let name = read_const_str(proto, name_c)?.to_owned();
            let Value::Obj(closure) = fiber.stack.pop().unwrap_or(Value::Null) else {
                return Err(ReshError::new("define: expected closure"));
            };
            env.defines
                .insert(name.clone(), DefineEntry { closure, is_stroke });
            env.host.register_define_command(&name, is_stroke);
        }
        Op::GetDollar => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, idx)?;
            let val = resolve_dollar(name, env)?;
            fiber.stack.push(val);
        }
        Op::SetDollar => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, idx)?.to_owned();
            let val = *fiber.stack.last().unwrap();
            if env.public_vars.contains_key(&name) {
                env.public_vars.insert(name, val);
            } else if env.host.get_cvar(&name).is_some() {
                env.host.set_cvar(&name, val)?;
            } else {
                env.public_vars.insert(name, val);
            }
        }
        Op::BuildList => {
            let count = read_u16_at(code, ip)? as usize;
            ip += 2;
            let start = fiber.stack.len().saturating_sub(count);
            let items = fiber.stack.split_off(start);
            let r = env.heap.alloc_list(items)?;
            fiber.stack.push(Value::Obj(r));
        }
        Op::BuildMap => {
            let count = read_u16_at(code, ip)? as usize;
            ip += 2;
            let start = fiber.stack.len().saturating_sub(count * 2);
            let raw = fiber.stack.split_off(start);
            let mut map = HashMap::with_capacity(count);
            for pair in raw.chunks_exact(2) {
                let key = env.heap.format_value(pair[0]);
                map.insert(key, pair[1]);
            }
            let r = env.heap.alloc_map(map)?;
            fiber.stack.push(Value::Obj(r));
        }
        Op::GetProp => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let field = read_const_str(proto, idx)?;
            let obj = fiber.stack.pop().unwrap_or(Value::Null);
            let val = match obj {
                Value::Vec2([x, y]) => match field {
                    "x" => Value::Float(x),
                    "y" => Value::Float(y),
                    _ => return Err(ReshError::new(format!("vec2 has no field '{field}'"))),
                },
                Value::HostProxy(proxy) => get_proxy_prop(proxy, field, env.host, env.heap)?,
                Value::Obj(r) => match env.heap.get(r) {
                    Some(HeapObj::Map(m)) => m.get(field).copied().unwrap_or(Value::Null),
                    _ => return Err(ReshError::new(format!("cannot read property '{field}'"))),
                },
                _ => return Err(ReshError::new(format!("cannot read property '{field}'"))),
            };
            fiber.stack.push(val);
        }
        Op::SetProp => {
            let idx = read_u16_at(code, ip)?;
            ip += 2;
            let field = read_const_str(proto, idx)?.to_owned();
            let val = fiber.stack.pop().unwrap_or(Value::Null);
            let obj = fiber.stack.pop().unwrap_or(Value::Null);
            match obj {
                Value::Obj(r) => match env.heap.get_mut(r) {
                    Some(HeapObj::Map(m)) => {
                        m.insert(field, val);
                        env.heap.sync_size(r);
                    }
                    _ => return Err(ReshError::new(format!("cannot set property '{field}'"))),
                },
                _ => return Err(ReshError::new(format!("cannot set property '{field}'"))),
            }
            fiber.stack.push(val);
        }
        Op::GetIndex => {
            let idx_val = fiber.stack.pop().unwrap_or(Value::Null);
            let obj = fiber.stack.pop().unwrap_or(Value::Null);
            let res = eval_get_index(obj, idx_val, env.heap)?;
            fiber.stack.push(res);
        }
        Op::SetIndex => {
            let val = fiber.stack.pop().unwrap_or(Value::Null);
            let idx_val = fiber.stack.pop().unwrap_or(Value::Null);
            let obj = fiber.stack.pop().unwrap_or(Value::Null);
            eval_set_index(obj, idx_val, val, env.heap)?;
            fiber.stack.push(val);
        }
        Op::Slice => {
            let flags = code.get(ip).copied().unwrap_or(0);
            ip += 1;
            let end_val = if flags & 2 != 0 {
                Some(fiber.stack.pop().unwrap_or(Value::Null))
            } else {
                None
            };
            let start_val = if flags & 1 != 0 {
                Some(fiber.stack.pop().unwrap_or(Value::Null))
            } else {
                None
            };
            let obj = fiber.stack.pop().unwrap_or(Value::Null);
            let inclusive = flags & 4 != 0;
            let res = eval_slice(obj, start_val, end_val, inclusive, env.heap)?;
            fiber.stack.push(res);
        }
        Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod | Op::Pow => {
            let b = fiber.stack.pop().unwrap_or(Value::Null);
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            let res = eval_arith(op, a, b, env.heap)?;
            fiber.stack.push(res);
        }
        Op::Neg => {
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            let res = match a {
                Value::Int(n) => Value::Int(
                    n.checked_neg()
                        .ok_or_else(|| ReshError::new("integer negation overflow"))?,
                ),
                Value::Float(f) => Value::Float(-f),
                Value::Vec2([x, y]) => Value::Vec2([-x, -y]),
                _ => return Err(ReshError::new("unary '-' expects number or vec2")),
            };
            fiber.stack.push(res);
        }
        Op::Not => {
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            fiber.stack.push(Value::Bool(!a.as_bool_truthy(env.heap)));
        }
        Op::BitNot => {
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            let n = a
                .as_i64()
                .ok_or_else(|| ReshError::new("bitwise '~' expects int"))?;
            fiber.stack.push(Value::Int(!n));
        }
        Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr | Op::UShr => {
            let b = fiber.stack.pop().unwrap_or(Value::Null);
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            let res = eval_bitwise(op, a, b)?;
            fiber.stack.push(res);
        }
        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::RegexMatch | Op::In => {
            let b = fiber.stack.pop().unwrap_or(Value::Null);
            let a = fiber.stack.pop().unwrap_or(Value::Null);
            let res = eval_cmp(op, a, b, env.heap)?;
            fiber.stack.push(Value::Bool(res));
        }
        Op::Jump => {
            let rel = read_i32_at(code, ip)?;
            ip = ((ip + 4) as isize + rel as isize) as usize;
        }
        Op::JumpIfFalse => {
            let rel = read_i32_at(code, ip)?;
            ip += 4;
            let cond = fiber.stack.pop().unwrap_or(Value::Null);
            if !cond.as_bool_truthy(env.heap) {
                ip = (ip as isize + rel as isize) as usize;
            }
        }
        Op::JumpIfFalsePeek => {
            let rel = read_i32_at(code, ip)?;
            ip += 4;
            let cond = *fiber.stack.last().unwrap_or(&Value::Null);
            if !cond.as_bool_truthy(env.heap) {
                ip = (ip as isize + rel as isize) as usize;
            }
        }
        Op::JumpIfTruePeek => {
            let rel = read_i32_at(code, ip)?;
            ip += 4;
            let cond = *fiber.stack.last().unwrap_or(&Value::Null);
            if cond.as_bool_truthy(env.heap) {
                ip = (ip as isize + rel as isize) as usize;
            }
        }
        Op::JumpIfNotNullPeek => {
            let rel = read_i32_at(code, ip)?;
            ip += 4;
            let top = *fiber.stack.last().unwrap_or(&Value::Null);
            if !matches!(top, Value::Null) {
                ip = (ip as isize + rel as isize) as usize;
            }
        }
        Op::TryPush => {
            let rel = read_i32_at(code, ip)?;
            ip += 4;
            let catch_ip = (ip as isize + rel as isize) as usize;
            let frame_depth = fiber.frames.len() - 1;
            let stack_len = fiber.stack.len();
            fiber
                .frames
                .last_mut()
                .unwrap()
                .try_handlers
                .push(TryHandler {
                    frame_depth,
                    stack_len,
                    catch_ip,
                });
        }
        Op::TryPop => {
            fiber.frames.last_mut().unwrap().try_handlers.pop();
        }
        Op::Closure => {
            let proto_idx = read_u16_at(code, ip)?;
            ip += 2;
            let sub_proto = match proto.constants.get(proto_idx as usize) {
                Some(ConstVal::Proto(p)) => p.clone(),
                _ => return Err(ReshError::new("expected function proto constant")),
            };
            let mut upvalues = Vec::with_capacity(sub_proto.upvalues.len());
            for _ in 0..sub_proto.upvalues.len() {
                let is_local = code.get(ip).copied().unwrap_or(0) != 0;
                let idx = read_u16_at(code, ip + 1)?;
                ip += 3;
                let uv_ref = if is_local {
                    capture_upvalue(fiber, stack_base + idx as usize, env.heap)?
                } else {
                    match env.heap.get(closure_ref) {
                        Some(HeapObj::Closure(c)) => c.upvalues[idx as usize],
                        _ => return Err(ReshError::new("invalid parent closure")),
                    }
                };
                upvalues.push(uv_ref);
            }
            let c_ref = env.heap.alloc_closure(ObjClosure {
                proto: sub_proto,
                upvalues,
            })?;
            fiber.stack.push(Value::Obj(c_ref));
        }
        Op::Call => {
            let argc = read_u16_at(code, ip)? as usize;
            ip += 2;
            fiber.frames.last_mut().unwrap().ip = ip;
            let callee_idx = fiber.stack.len() - 1 - argc;
            let callee = fiber.stack[callee_idx];
            match callee {
                Value::Obj(c_ref) if matches!(env.heap.get(c_ref), Some(HeapObj::Closure(_))) => {
                    push_closure_frame(fiber, c_ref, argc, env.heap)?;
                    return Ok(None);
                }
                Value::Builtin(id) => {
                    let args = fiber.stack.split_off(callee_idx + 1);
                    fiber.stack.pop();
                    let (val, wait) = call_builtin(id, &args, env)?;
                    fiber.stack.push(val);
                    if let Some(w) = wait {
                        return Ok(Some(w));
                    }
                    return Ok(None);
                }
                _ => return Err(ReshError::new("value is not callable")),
            }
        }
        Op::CallMethod => {
            let name_c = read_u16_at(code, ip)?;
            ip += 2;
            let argc = read_u16_at(code, ip)? as usize;
            ip += 2;
            let method = read_const_str(proto, name_c)?.to_owned();
            let args_start = fiber.stack.len() - argc;
            let args = fiber.stack.split_off(args_start);
            let recv = fiber.stack.pop().unwrap_or(Value::Null);
            fiber.frames.last_mut().unwrap().ip = ip;

            let res = if let Value::HostProxy(proxy) = recv {
                call_proxy_method(proxy, &method, &args, env.host, env.heap)?
            } else if is_higher_order_list_method(recv, &method, env.heap) {
                call_higher_order_list_method(recv, &method, &args, env)?
            } else {
                call_value_method(recv, &method, &args, env.heap)?
            };
            fiber.stack.push(res);
            return Ok(None);
        }
        Op::Return => {
            let ret = fiber.stack.pop().unwrap_or(Value::Null);
            close_upvalues_from(fiber, stack_base, env.heap);
            fiber.frames.pop();
            fiber.stack.truncate(stack_base);
            if !fiber.frames.is_empty() {
                let callee_idx = fiber.stack.len().saturating_sub(1);
                // Replace callee slot left beneath arguments
                if callee_idx < fiber.stack.len() {
                    fiber.stack[callee_idx] = ret;
                } else {
                    fiber.stack.push(ret);
                }
            } else {
                fiber.stack.push(ret);
            }
            return Ok(None);
        }
        Op::Format => {
            let spec_c = read_u16_at(code, ip)?;
            ip += 2;
            let spec = read_const_str(proto, spec_c)?;
            let val = fiber.stack.pop().unwrap_or(Value::Null);
            let formatted = format_with_spec(val, spec, env.heap)?;
            let r = env.heap.alloc_string(formatted)?;
            fiber.stack.push(Value::Obj(r));
        }
        Op::StrJoin => {
            let count = read_u16_at(code, ip)? as usize;
            ip += 2;
            let start = fiber.stack.len().saturating_sub(count);
            let parts = fiber.stack.split_off(start);
            let mut out = String::new();
            for p in parts {
                out.push_str(&env.heap.format_value(p));
            }
            let r = env.heap.alloc_string(out)?;
            fiber.stack.push(Value::Obj(r));
        }
        Op::ShellExec => {
            let raw_c = read_u16_at(code, ip)?;
            ip += 2;
            let raw = read_const_str(proto, raw_c)?.to_owned();
            fiber.frames.last_mut().unwrap().ip = ip;
            exec_shell_statement(&raw, false, fiber, stack_base, env)?;
            return Ok(None);
        }
        Op::ShellCapture => {
            let raw_c = read_u16_at(code, ip)?;
            ip += 2;
            let raw = read_const_str(proto, raw_c)?.to_owned();
            fiber.frames.last_mut().unwrap().ip = ip;
            let captured = exec_shell_statement(&raw, true, fiber, stack_base, env)?;
            let s_ref = env.heap.alloc_string(captured.trim_end_matches(&['\r', '\n'][..]))?;
            fiber.stack.push(Value::Obj(s_ref));
            return Ok(None);
        }
        Op::ExecIdent => {
            let name_c = read_u16_at(code, ip)?;
            ip += 2;
            let name = read_const_str(proto, name_c)?.to_owned();
            fiber.frames.last_mut().unwrap().ip = ip;
            if env.public_vars.contains_key(&name) {
                return Ok(None);
            }
            if env.defines.contains_key(&name) {
                dispatch_single_shell_cmd(&name, false, env)?;
                return Ok(None);
            }
            let (ok, lines) = env.host.exec_console_captured(&name);
            *env.last_status = if ok { 0 } else { 1 };
            if ok {
                for l in &lines {
                    env.host.print_console(l);
                }
                return Ok(None);
            }
            return Err(ReshError::new(format!(
                "undefined identifier or command '{name}'"
            )));
        }
    }

    fiber.frames.last_mut().unwrap().ip = ip;
    Ok(None)
}

fn const_to_value(c: &ConstVal, heap: &mut Heap) -> Result<Value, ReshError> {
    Ok(match c {
        ConstVal::Null => Value::Null,
        ConstVal::Bool(b) => Value::Bool(*b),
        ConstVal::Int(n) => Value::Int(*n),
        ConstVal::Float(f) => Value::Float(*f),
        ConstVal::Str(s) => Value::Obj(heap.alloc_string(s)?),
        ConstVal::Proto(_) => return Err(ReshError::new("unexpected raw proto constant")),
    })
}

fn capture_upvalue(fiber: &mut Fiber, stack_idx: usize, heap: &mut Heap) -> Result<GcRef, ReshError> {
    for &uv_ref in &fiber.open_upvalues {
        if let Some(HeapObj::Upvalue(UpvalueState::Open {
            fiber_id,
            stack_idx: idx,
        })) = heap.get(uv_ref)
            && *fiber_id == fiber.id
            && *idx == stack_idx
        {
            return Ok(uv_ref);
        }
    }
    let uv = heap.alloc_upvalue(UpvalueState::Open {
        fiber_id: fiber.id,
        stack_idx,
    })?;
    fiber.open_upvalues.push(uv);
    Ok(uv)
}

fn close_upvalues_from(fiber: &mut Fiber, from_idx: usize, heap: &mut Heap) {
    let mut keep = Vec::new();
    for &uv_ref in &fiber.open_upvalues {
        let should_close = match heap.get(uv_ref) {
            Some(HeapObj::Upvalue(UpvalueState::Open {
                fiber_id,
                stack_idx,
            })) => *fiber_id == fiber.id && *stack_idx >= from_idx,
            _ => false,
        };
        if should_close {
            let val = match heap.get(uv_ref) {
                Some(HeapObj::Upvalue(UpvalueState::Open { stack_idx, .. })) => {
                    fiber.stack.get(*stack_idx).copied().unwrap_or(Value::Null)
                }
                _ => Value::Null,
            };
            if let Some(HeapObj::Upvalue(state)) = heap.get_mut(uv_ref) {
                *state = UpvalueState::Closed(val);
            }
        } else {
            keep.push(uv_ref);
        }
    }
    fiber.open_upvalues = keep;
}

fn read_upvalue(uv_ref: GcRef, fiber: &Fiber, heap: &Heap) -> Result<Value, ReshError> {
    match heap.get(uv_ref) {
        Some(HeapObj::Upvalue(UpvalueState::Closed(v))) => Ok(*v),
        Some(HeapObj::Upvalue(UpvalueState::Open {
            fiber_id,
            stack_idx,
        })) => {
            if *fiber_id == fiber.id {
                Ok(fiber.stack.get(*stack_idx).copied().unwrap_or(Value::Null))
            } else {
                Err(ReshError::new("open upvalue belongs to another fiber"))
            }
        }
        _ => Err(ReshError::new("invalid upvalue reference")),
    }
}

fn write_upvalue(
    uv_ref: GcRef,
    val: Value,
    fiber: &mut Fiber,
    heap: &mut Heap,
) -> Result<(), ReshError> {
    match heap.get_mut(uv_ref) {
        Some(HeapObj::Upvalue(UpvalueState::Closed(slot))) => {
            *slot = val;
            Ok(())
        }
        Some(HeapObj::Upvalue(UpvalueState::Open {
            fiber_id,
            stack_idx,
        })) => {
            if *fiber_id == fiber.id {
                let idx = *stack_idx;
                if idx < fiber.stack.len() {
                    fiber.stack[idx] = val;
                }
                Ok(())
            } else {
                Err(ReshError::new("open upvalue belongs to another fiber"))
            }
        }
        _ => Err(ReshError::new("invalid upvalue reference")),
    }
}

fn resolve_dollar(name: &str, env: &mut VmEnv<'_>) -> Result<Value, ReshError> {
    match name {
        "?" => return Ok(Value::Int(*env.last_status as i64)),
        "#" => return Ok(Value::Int(env.script_args.len() as i64)),
        "*" => {
            return Ok(Value::Obj(
                env.heap.alloc_string(env.script_args.join(" "))?,
            ));
        }
        "@" => {
            let mut items = Vec::with_capacity(env.script_args.len());
            for a in env.script_args {
                items.push(Value::Obj(env.heap.alloc_string(a)?));
            }
            return Ok(Value::Obj(env.heap.alloc_list(items)?));
        }
        "stroke" => return Ok(Value::Bool(env.stroke_val)),
        _ => {}
    }
    if let Ok(idx) = name.parse::<usize>()
        && idx >= 1
    {
        return match env.script_args.get(idx - 1) {
            Some(s) => Ok(Value::Obj(env.heap.alloc_string(s)?)),
            None => Ok(Value::Null),
        };
    }
    if let Some(&v) = env
        .active_locals
        .iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
    {
        return Ok(v);
    }
    if let Some(&v) = env.public_vars.get(name) {
        return Ok(v);
    }
    if let Some(proxy) = resolve_root_proxy(name) {
        return Ok(Value::HostProxy(proxy));
    }
    if let Some(cvar) = env.host.get_cvar(name) {
        return Ok(cvar);
    }
    if let Some(s) = env.host.get_cvar_str(name) {
        return Ok(Value::Obj(env.heap.alloc_string(s)?));
    }
    Ok(Value::Null)
}

fn resolve_global(name: &str, env: &mut VmEnv<'_>) -> Result<Value, ReshError> {
    if let Some(&v) = env
        .active_locals
        .iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
    {
        return Ok(v);
    }
    if let Some(&v) = env.public_vars.get(name) {
        return Ok(v);
    }
    if let Some(def) = env.defines.get(name) {
        return Ok(Value::Obj(def.closure));
    }
    if let Some(c) = resolve_math_constant(name) {
        return Ok(Value::Float(c));
    }
    if let Some(b) = resolve_builtin(name) {
        return Ok(Value::Builtin(b));
    }
    Err(ReshError::new(format!("undefined identifier '{name}'")))
}

fn resolve_math_constant(name: &str) -> Option<f64> {
    Some(match name {
        "PI" => std::f64::consts::PI,
        "TAU" => std::f64::consts::TAU,
        "E" => std::f64::consts::E,
        "INF" => f64::INFINITY,
        "NAN" => f64::NAN,
        _ => return None,
    })
}

pub fn resolve_builtin(name: &str) -> Option<BuiltinId> {
    Some(match name {
        "typeof" => BuiltinId::TypeOf,
        "is_null" => BuiltinId::IsNull,
        "is_bool" => BuiltinId::IsBool,
        "is_int" => BuiltinId::IsInt,
        "is_float" => BuiltinId::IsFloat,
        "is_num" => BuiltinId::IsNum,
        "is_str" => BuiltinId::IsStr,
        "is_vec2" => BuiltinId::IsVec2,
        "is_list" => BuiltinId::IsList,
        "is_map" => BuiltinId::IsMap,
        "is_fn" => BuiltinId::IsFn,
        "int" => BuiltinId::ToInt,
        "float" => BuiltinId::ToFloat,
        "bool" => BuiltinId::ToBool,
        "str" => BuiltinId::ToStr,
        "parse_int" => BuiltinId::ParseInt,
        "parse_float" => BuiltinId::ParseFloat,
        "hex" => BuiltinId::Hex,
        "bin" => BuiltinId::Bin,
        "oct" => BuiltinId::Oct,
        "fixed" => BuiltinId::Fixed,
        "len" => BuiltinId::Len,
        "range" => BuiltinId::Range,
        "wrapping_add" => BuiltinId::WrappingAdd,
        "wrapping_sub" => BuiltinId::WrappingSub,
        "wrapping_mul" => BuiltinId::WrappingMul,
        "bit_get" => BuiltinId::BitGet,
        "bit_set" => BuiltinId::BitSet,
        "bit_clear" => BuiltinId::BitClear,
        "bit_toggle" => BuiltinId::BitToggle,
        "popcount" => BuiltinId::PopCount,
        "clz" => BuiltinId::Clz,
        "ctz" => BuiltinId::Ctz,
        "rotl" => BuiltinId::Rotl,
        "rotr" => BuiltinId::Rotr,
        "abs" => BuiltinId::Abs,
        "sign" => BuiltinId::Sign,
        "floor" => BuiltinId::Floor,
        "ceil" => BuiltinId::Ceil,
        "round" => BuiltinId::Round,
        "trunc" => BuiltinId::Trunc,
        "fract" => BuiltinId::Fract,
        "min" => BuiltinId::Min,
        "max" => BuiltinId::Max,
        "clamp" => BuiltinId::Clamp,
        "lerp" => BuiltinId::Lerp,
        "mix" => BuiltinId::Mix,
        "inv_lerp" => BuiltinId::InvLerp,
        "step" => BuiltinId::Step,
        "smoothstep" => BuiltinId::SmoothStep,
        "sqrt" => BuiltinId::Sqrt,
        "cbrt" => BuiltinId::Cbrt,
        "pow" => BuiltinId::Pow,
        "exp" => BuiltinId::Exp,
        "log" => BuiltinId::Log,
        "log2" => BuiltinId::Log2,
        "log10" => BuiltinId::Log10,
        "hypot" => BuiltinId::Hypot,
        "sin" => BuiltinId::Sin,
        "cos" => BuiltinId::Cos,
        "tan" => BuiltinId::Tan,
        "asin" => BuiltinId::Asin,
        "acos" => BuiltinId::Acos,
        "atan" => BuiltinId::Atan,
        "atan2" => BuiltinId::Atan2,
        "sinh" => BuiltinId::Sinh,
        "cosh" => BuiltinId::Cosh,
        "tanh" => BuiltinId::Tanh,
        "deg" => BuiltinId::Deg,
        "rad" => BuiltinId::Rad,
        "rand" => BuiltinId::Rand,
        "rand_range" => BuiltinId::RandRange,
        "divmod" => BuiltinId::DivMod,
        "mod_euclid" => BuiltinId::ModEuclid,
        "wrap" => BuiltinId::Wrap,
        "gcd" => BuiltinId::Gcd,
        "lcm" => BuiltinId::Lcm,
        "approx_eq" => BuiltinId::ApproxEq,
        "is_nan" => BuiltinId::IsNan,
        "is_inf" => BuiltinId::IsInf,
        "is_finite" => BuiltinId::IsFinite,
        "solve_linear" => BuiltinId::SolveLinear,
        "solve_quadratic" => BuiltinId::SolveQuadratic,
        "solve_2x2" => BuiltinId::Solve2x2,
        "line_intersect" => BuiltinId::LineIntersect,
        "map_range" => BuiltinId::MapRange,
        "vec2" => BuiltinId::Vec2,
        "dot" => BuiltinId::Dot,
        "cross" => BuiltinId::Cross,
        "perp" => BuiltinId::Perp,
        "length" => BuiltinId::Length,
        "length_sq" => BuiltinId::LengthSq,
        "normalize" => BuiltinId::Normalize,
        "clamp_len" => BuiltinId::ClampLen,
        "distance" => BuiltinId::Distance,
        "dist_to_segment" => BuiltinId::DistToSegment,
        "angle" => BuiltinId::Angle,
        "angle_between" => BuiltinId::AngleBetween,
        "from_angle" => BuiltinId::FromAngle,
        "rotate" => BuiltinId::Rotate,
        "proj" => BuiltinId::Proj,
        "reflect" => BuiltinId::Reflect,
        "predict_gravity" => BuiltinId::PredictGravity,
        "ray_tile_hit" => BuiltinId::RayTileHit,
        "wait_ms" => BuiltinId::WaitMs,
        "wait_ticks" => BuiltinId::WaitTicks,
        "after" => BuiltinId::After,
        "every" => BuiltinId::Every,
        "cancel" => BuiltinId::Cancel,
        "on" => BuiltinId::On,
        "off" => BuiltinId::Off,
        "run" => BuiltinId::Run,
        "run_async" => BuiltinId::RunAsync,
        "print" => BuiltinId::Print,
        _ => return None,
    })
}

fn call_builtin(
    id: BuiltinId,
    args: &[Value],
    env: &mut VmEnv<'_>,
) -> Result<(Value, Option<WaitCondition>), ReshError> {
    match id {
        BuiltinId::TypeOf
        | BuiltinId::IsNull
        | BuiltinId::IsBool
        | BuiltinId::IsInt
        | BuiltinId::IsFloat
        | BuiltinId::IsNum
        | BuiltinId::IsStr
        | BuiltinId::IsVec2
        | BuiltinId::IsList
        | BuiltinId::IsMap
        | BuiltinId::IsFn
        | BuiltinId::ToInt
        | BuiltinId::ToFloat
        | BuiltinId::ToBool
        | BuiltinId::ToStr
        | BuiltinId::ParseInt
        | BuiltinId::ParseFloat
        | BuiltinId::Hex
        | BuiltinId::Bin
        | BuiltinId::Oct
        | BuiltinId::Fixed
        | BuiltinId::Len
        | BuiltinId::Range
        | BuiltinId::WrappingAdd
        | BuiltinId::WrappingSub
        | BuiltinId::WrappingMul => Ok((call_type_builtin(id, args, env.heap)?, None)),

        BuiltinId::BitGet
        | BuiltinId::BitSet
        | BuiltinId::BitClear
        | BuiltinId::BitToggle
        | BuiltinId::PopCount
        | BuiltinId::Clz
        | BuiltinId::Ctz
        | BuiltinId::Rotl
        | BuiltinId::Rotr
        | BuiltinId::Abs
        | BuiltinId::Sign
        | BuiltinId::Floor
        | BuiltinId::Ceil
        | BuiltinId::Round
        | BuiltinId::Trunc
        | BuiltinId::Fract
        | BuiltinId::Min
        | BuiltinId::Max
        | BuiltinId::Clamp
        | BuiltinId::Lerp
        | BuiltinId::Mix
        | BuiltinId::InvLerp
        | BuiltinId::Step
        | BuiltinId::SmoothStep
        | BuiltinId::Sqrt
        | BuiltinId::Cbrt
        | BuiltinId::Pow
        | BuiltinId::Exp
        | BuiltinId::Log
        | BuiltinId::Log2
        | BuiltinId::Log10
        | BuiltinId::Hypot
        | BuiltinId::Sin
        | BuiltinId::Cos
        | BuiltinId::Tan
        | BuiltinId::Asin
        | BuiltinId::Acos
        | BuiltinId::Atan
        | BuiltinId::Atan2
        | BuiltinId::Sinh
        | BuiltinId::Cosh
        | BuiltinId::Tanh
        | BuiltinId::Deg
        | BuiltinId::Rad
        | BuiltinId::Rand
        | BuiltinId::RandRange
        | BuiltinId::DivMod
        | BuiltinId::ModEuclid
        | BuiltinId::Wrap
        | BuiltinId::Gcd
        | BuiltinId::Lcm
        | BuiltinId::ApproxEq
        | BuiltinId::IsNan
        | BuiltinId::IsInf
        | BuiltinId::IsFinite
        | BuiltinId::SolveLinear
        | BuiltinId::SolveQuadratic
        | BuiltinId::Solve2x2
        | BuiltinId::LineIntersect
        | BuiltinId::MapRange
        | BuiltinId::Vec2
        | BuiltinId::Dot
        | BuiltinId::Cross
        | BuiltinId::Perp
        | BuiltinId::Length
        | BuiltinId::LengthSq
        | BuiltinId::Normalize
        | BuiltinId::ClampLen
        | BuiltinId::Distance
        | BuiltinId::DistToSegment
        | BuiltinId::Angle
        | BuiltinId::AngleBetween
        | BuiltinId::FromAngle
        | BuiltinId::Rotate
        | BuiltinId::Proj
        | BuiltinId::Reflect
        | BuiltinId::PredictGravity
        | BuiltinId::RayTileHit => {
            let val = with_collision_query(env.host, |col| {
                call_algebra_builtin(id, args, env.heap, env.rng_state, col)
            })?;
            Ok((val, None))
        }

        BuiltinId::WaitMs => {
            let ms = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("wait_ms: expected integer milliseconds"))?
                .max(0) as u64;
            let until = env.host.current_time_ms().saturating_add(ms);
            Ok((Value::Null, Some(WaitCondition::WaitUntilMs(until))))
        }
        BuiltinId::WaitTicks => {
            let ticks = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("wait_ticks: expected integer tick count"))?
                .max(1);
            let until = env.host.current_tick().saturating_add(ticks);
            Ok((Value::Null, Some(WaitCondition::WaitUntilTick(until))))
        }
        BuiltinId::After | BuiltinId::Every => {
            let periodic = matches!(id, BuiltinId::Every);
            let name = if periodic { "every" } else { "after" };
            if args.len() != 2 {
                return Err(ReshError::new(format!("{name}: expected (ms, callback)")));
            }
            let ms = args[0]
                .as_i64()
                .ok_or_else(|| ReshError::new(format!("{name}: ms must be int")))?
                .max(1) as u64;
            let Value::Obj(cb_ref) = args[1] else {
                return Err(ReshError::new(format!("{name}: callback must be function")));
            };
            let label = match env.heap.get(cb_ref) {
                Some(HeapObj::Closure(c)) => c.proto.name.clone(),
                _ => return Err(ReshError::new(format!("{name}: callback must be function"))),
            };
            if env.scheduler.timers.len() >= MAX_TIMERS {
                return Err(ReshError::new("timer limit exceeded (128)"));
            }
            let tid = env.scheduler.alloc_id();
            let now = env.host.current_time_ms();
            env.scheduler.timers.push(TimerTask {
                id: tid,
                label,
                interval_ms: ms,
                next_fire_ms: now.saturating_add(ms),
                periodic,
                callback: cb_ref,
            });
            Ok((Value::Int(tid as i64), None))
        }
        BuiltinId::Cancel | BuiltinId::Off => {
            let tid = args
                .first()
                .and_then(|v| v.as_i64())
                .ok_or_else(|| ReshError::new("cancel/off: expected numeric handle id"))?;
            let removed = tid > 0 && env.scheduler.cancel_id(tid as u64);
            Ok((Value::Bool(removed), None))
        }
        BuiltinId::On => {
            if args.len() != 2 {
                return Err(ReshError::new("on: expected (event_name, callback)"));
            }
            let ev_name = match args[0] {
                Value::Obj(r) => env
                    .heap
                    .as_str(r)
                    .map(str::to_owned)
                    .ok_or_else(|| ReshError::new("on: event name must be string"))?,
                _ => return Err(ReshError::new("on: event name must be string")),
            };
            let Value::Obj(cb_ref) = args[1] else {
                return Err(ReshError::new("on: callback must be function"));
            };
            if !matches!(env.heap.get(cb_ref), Some(HeapObj::Closure(_))) {
                return Err(ReshError::new("on: callback must be function"));
            }
            if env.scheduler.subs.len() >= MAX_EVENT_SUBS {
                return Err(ReshError::new("event subscription limit exceeded (128)"));
            }
            let sid = env.scheduler.alloc_id();
            env.scheduler.subs.push(EventSubscription {
                id: sid,
                event_name: ev_name,
                callback: cb_ref,
            });
            Ok((Value::Int(sid as i64), None))
        }
        BuiltinId::Run => {
            if env.host.is_untrusted_context() || !env.host.allow_run() {
                return Err(ReshError::new(
                    "run: disabled in this context (enable with re_resh_allow_run 1; forbidden in map/rcon)",
                ));
            }
            let (cmd, proc_args, timeout_ms, stdin_data, _) = parse_run_args(args, env.heap, false)?;
            let res = execute_sync(&cmd, &proc_args, timeout_ms, stdin_data.as_deref());
            *env.last_status = if res.ok { 0 } else { res.code };
            Ok((res.into_map_value(env.heap)?, None))
        }
        BuiltinId::RunAsync => {
            if env.host.is_untrusted_context() || !env.host.allow_run() {
                return Err(ReshError::new(
                    "run_async: disabled in this context (enable with re_resh_allow_run 1; forbidden in map/rcon)",
                ));
            }
            let (cmd, proc_args, timeout_ms, stdin_data, cb_opt) =
                parse_run_args(args, env.heap, true)?;
            let cb = cb_opt.unwrap();
            let pid = env.scheduler.alloc_id();
            let pending = spawn_async(pid, cmd, proc_args, timeout_ms, stdin_data, cb);
            env.scheduler.pending_procs.push(pending);
            Ok((Value::Int(pid as i64), None))
        }
        BuiltinId::Print => {
            let parts: Vec<String> = args.iter().map(|&v| env.heap.format_value(v)).collect();
            env.host.print_console(&parts.join(" "));
            Ok((Value::Null, None))
        }
    }
}

fn eval_arith(op: Op, a: Value, b: Value, heap: &mut Heap) -> Result<Value, ReshError> {
    match op {
        Op::Add => match (a, b) {
            (Value::Int(x), Value::Int(y)) => x
                .checked_add(y)
                .map(Value::Int)
                .ok_or_else(|| ReshError::new("integer addition overflow")),
            (Value::Int(x), Value::Float(y)) => Ok(Value::Float((x as f64) + y)),
            (Value::Float(x), Value::Int(y)) => Ok(Value::Float(x + (y as f64))),
            (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x + y)),
            (Value::Vec2(x), Value::Vec2(y)) => Ok(Value::Vec2([x[0] + y[0], x[1] + y[1]])),
            (Value::Obj(ra), Value::Obj(rb)) => match (heap.get(ra), heap.get(rb)) {
                (Some(HeapObj::String(sa)), Some(HeapObj::String(sb))) => {
                    let joined = format!("{sa}{sb}");
                    Ok(Value::Obj(heap.alloc_string(joined)?))
                }
                (Some(HeapObj::List(la)), Some(HeapObj::List(lb))) => {
                    let mut out = la.clone();
                    out.extend_from_slice(lb);
                    Ok(Value::Obj(heap.alloc_list(out)?))
                }
                _ => Err(ReshError::new("'+' expects matching numbers, vec2, strings, or lists")),
            },
            _ => Err(ReshError::new("'+' expects matching numbers, vec2, strings, or lists")),
        },
        Op::Sub => match (a, b) {
            (Value::Int(x), Value::Int(y)) => x
                .checked_sub(y)
                .map(Value::Int)
                .ok_or_else(|| ReshError::new("integer subtraction overflow")),
            (Value::Int(x), Value::Float(y)) => Ok(Value::Float((x as f64) - y)),
            (Value::Float(x), Value::Int(y)) => Ok(Value::Float(x - (y as f64))),
            (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x - y)),
            (Value::Vec2(x), Value::Vec2(y)) => Ok(Value::Vec2([x[0] - y[0], x[1] - y[1]])),
            _ => Err(ReshError::new("'-' expects numbers or vec2")),
        },
        Op::Mul => match (a, b) {
            (Value::Int(x), Value::Int(y)) => x
                .checked_mul(y)
                .map(Value::Int)
                .ok_or_else(|| ReshError::new("integer multiplication overflow")),
            (Value::Int(x), Value::Float(y)) => Ok(Value::Float((x as f64) * y)),
            (Value::Float(x), Value::Int(y)) => Ok(Value::Float(x * (y as f64))),
            (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x * y)),
            (Value::Vec2(v), Value::Int(k)) => Ok(Value::Vec2([v[0] * (k as f64), v[1] * (k as f64)])),
            (Value::Vec2(v), Value::Float(k)) => Ok(Value::Vec2([v[0] * k, v[1] * k])),
            (Value::Int(k), Value::Vec2(v)) => Ok(Value::Vec2([v[0] * (k as f64), v[1] * (k as f64)])),
            (Value::Float(k), Value::Vec2(v)) => Ok(Value::Vec2([v[0] * k, v[1] * k])),
            (Value::Obj(r), Value::Int(n)) => multiply_seq(r, n, heap),
            (Value::Int(n), Value::Obj(r)) => multiply_seq(r, n, heap),
            _ => Err(ReshError::new("'*' expects numbers, vec2*scalar, or sequence*int")),
        },
        Op::Div => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => {
                if y == 0.0 {
                    Err(ReshError::new("division by zero"))
                } else {
                    Ok(Value::Float(x / y))
                }
            }
            _ => match (a.as_vec2(), b.as_f64()) {
                (Some(v), Some(k)) => {
                    if k == 0.0 {
                        Err(ReshError::new("vector division by zero"))
                    } else {
                        Ok(Value::Vec2([v[0] / k, v[1] / k]))
                    }
                }
                _ => Err(ReshError::new("'/' expects numbers or vec2 / scalar")),
            },
        },
        Op::FloorDiv => match (a, b) {
            (Value::Int(x), Value::Int(y)) => {
                if y == 0 {
                    Err(ReshError::new("integer division by zero"))
                } else {
                    x.checked_div_euclid(y)
                        .map(Value::Int)
                        .ok_or_else(|| ReshError::new("integer division overflow"))
                }
            }
            _ => match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => {
                    if y == 0.0 {
                        Err(ReshError::new("division by zero"))
                    } else {
                        Ok(Value::Float((x / y).floor()))
                    }
                }
                _ => Err(ReshError::new("'//' expects numbers")),
            },
        },
        Op::Mod => match (a, b) {
            (Value::Int(x), Value::Int(y)) => {
                if y == 0 {
                    Err(ReshError::new("modulo by zero"))
                } else {
                    x.checked_rem(y)
                        .map(Value::Int)
                        .ok_or_else(|| ReshError::new("integer modulo overflow"))
                }
            }
            _ => match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => {
                    if y == 0.0 {
                        Err(ReshError::new("modulo by zero"))
                    } else {
                        Ok(Value::Float(x % y))
                    }
                }
                _ => Err(ReshError::new("'%' expects numbers")),
            },
        },
        Op::Pow => match (a, b) {
            (Value::Int(x), Value::Int(y)) if y >= 0 => {
                let exp = u32::try_from(y).map_err(|_| ReshError::new("exponent too large"))?;
                x.checked_pow(exp)
                    .map(Value::Int)
                    .ok_or_else(|| ReshError::new("integer power overflow"))
            }
            _ => match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => Ok(Value::Float(x.powf(y))),
                _ => Err(ReshError::new("'**' expects numbers")),
            },
        },
        _ => unreachable!(),
    }
}

fn multiply_seq(r: GcRef, n: i64, heap: &mut Heap) -> Result<Value, ReshError> {
    if n < 0 || n > 100_000 {
        return Err(ReshError::new("repeat count out of range (0..=100000)"));
    }
    let count = n as usize;
    match heap.get(r).cloned() {
        Some(HeapObj::String(s)) => Ok(Value::Obj(heap.alloc_string(s.repeat(count))?)),
        Some(HeapObj::List(items)) => {
            if items.len().saturating_mul(count) > 200_000 {
                return Err(ReshError::new("repeated list exceeds size limit"));
            }
            let mut out = Vec::with_capacity(items.len() * count);
            for _ in 0..count {
                out.extend_from_slice(&items);
            }
            Ok(Value::Obj(heap.alloc_list(out)?))
        }
        _ => Err(ReshError::new("'*' expects numbers, string*int, or list*int")),
    }
}

fn eval_bitwise(op: Op, a: Value, b: Value) -> Result<Value, ReshError> {
    let x = a
        .as_i64()
        .ok_or_else(|| ReshError::new("bitwise operators require int operands"))?;
    let y = b
        .as_i64()
        .ok_or_else(|| ReshError::new("bitwise operators require int operands"))?;
    Ok(Value::Int(match op {
        Op::BitAnd => x & y,
        Op::BitOr => x | y,
        Op::BitXor => x ^ y,
        Op::Shl => {
            if !(0..64).contains(&y) {
                return Err(ReshError::new("bit shift amount must be in 0..64"));
            }
            x.wrapping_shl(y as u32)
        }
        Op::Shr => {
            if !(0..64).contains(&y) {
                return Err(ReshError::new("bit shift amount must be in 0..64"));
            }
            x.wrapping_shr(y as u32)
        }
        Op::UShr => {
            if !(0..64).contains(&y) {
                return Err(ReshError::new("bit shift amount must be in 0..64"));
            }
            ((x as u64).wrapping_shr(y as u32)) as i64
        }
        _ => unreachable!(),
    }))
}

fn eval_cmp(op: Op, a: Value, b: Value, heap: &Heap) -> Result<bool, ReshError> {
    Ok(match op {
        Op::Eq => heap.deep_eq(a, b),
        Op::Ne => !heap.deep_eq(a, b),
        Op::Lt => compare_values(a, b, heap)?.is_lt(),
        Op::Le => compare_values(a, b, heap)?.is_le(),
        Op::Gt => compare_values(a, b, heap)?.is_gt(),
        Op::Ge => compare_values(a, b, heap)?.is_ge(),
        Op::RegexMatch => {
            let text = match a {
                Value::Obj(r) => heap
                    .as_str(r)
                    .ok_or_else(|| ReshError::new("'=~' expects string left operand"))?,
                _ => return Err(ReshError::new("'=~' expects string left operand")),
            };
            let pat = match b {
                Value::Obj(r) => heap
                    .as_str(r)
                    .ok_or_else(|| ReshError::new("'=~' expects string pattern"))?,
                _ => return Err(ReshError::new("'=~' expects string pattern")),
            };
            super::types::regex_is_match(text, pat)?
        }
        Op::In => match b {
            Value::Obj(r) => match heap.get(r) {
                Some(HeapObj::List(items)) => items.iter().any(|&it| heap.deep_eq(it, a)),
                Some(HeapObj::Map(map)) => {
                    let key = match a {
                        Value::Obj(kr) => heap
                            .as_str(kr)
                            .ok_or_else(|| ReshError::new("'in' map key must be string"))?,
                        _ => return Err(ReshError::new("'in' map key must be string")),
                    };
                    map.contains_key(key)
                }
                Some(HeapObj::String(hay)) => {
                    let needle = match a {
                        Value::Obj(nr) => heap
                            .as_str(nr)
                            .ok_or_else(|| ReshError::new("'in' string needle must be string"))?,
                        _ => return Err(ReshError::new("'in' string needle must be string")),
                    };
                    hay.contains(needle)
                }
                _ => return Err(ReshError::new("'in' right operand must be list, map, or string")),
            },
            _ => return Err(ReshError::new("'in' right operand must be list, map, or string")),
        },
        _ => unreachable!(),
    })
}

fn eval_get_index(obj: Value, idx: Value, heap: &mut Heap) -> Result<Value, ReshError> {
    let Value::Obj(r) = obj else {
        return Err(ReshError::new("indexing requires list, map, or string"));
    };
    match heap.get(r) {
        Some(HeapObj::List(items)) => {
            let i = idx
                .as_i64()
                .ok_or_else(|| ReshError::new("list index must be int"))?;
            let pos = resolve_index(i, items.len())?;
            Ok(items[pos])
        }
        Some(HeapObj::String(s)) => {
            let i = idx
                .as_i64()
                .ok_or_else(|| ReshError::new("string index must be int"))?;
            let chars: Vec<char> = s.chars().collect();
            let pos = resolve_index(i, chars.len())?;
            Ok(Value::Obj(heap.alloc_string(chars[pos].to_string())?))
        }
        Some(HeapObj::Map(m)) => {
            let key = match idx {
                Value::Obj(kr) => heap
                    .as_str(kr)
                    .ok_or_else(|| ReshError::new("map key must be string"))?,
                _ => return Err(ReshError::new("map key must be string")),
            };
            m.get(key)
                .copied()
                .ok_or_else(|| ReshError::new(format!("missing map key '{key}'")))
        }
        _ => Err(ReshError::new("indexing requires list, map, or string")),
    }
}

fn eval_set_index(obj: Value, idx: Value, val: Value, heap: &mut Heap) -> Result<(), ReshError> {
    let Value::Obj(r) = obj else {
        return Err(ReshError::new("index assignment requires list or map"));
    };
    match heap.get(r) {
        Some(HeapObj::List(_)) => {
            let i = idx
                .as_i64()
                .ok_or_else(|| ReshError::new("list index must be int"))?;
            let Some(HeapObj::List(items)) = heap.get_mut(r) else {
                unreachable!();
            };
            let pos = resolve_index(i, items.len())?;
            items[pos] = val;
            Ok(())
        }
        Some(HeapObj::Map(_)) => {
            let key = match idx {
                Value::Obj(kr) => heap
                    .as_str(kr)
                    .map(str::to_owned)
                    .ok_or_else(|| ReshError::new("map key must be string"))?,
                _ => return Err(ReshError::new("map key must be string")),
            };
            if let Some(HeapObj::Map(m)) = heap.get_mut(r) {
                m.insert(key, val);
            }
            heap.sync_size(r);
            Ok(())
        }
        _ => Err(ReshError::new("index assignment requires list or map")),
    }
}

fn eval_slice(
    obj: Value,
    start: Option<Value>,
    end: Option<Value>,
    inclusive: bool,
    heap: &mut Heap,
) -> Result<Value, ReshError> {
    let start_i = start
        .map(|v| {
            v.as_i64()
                .ok_or_else(|| ReshError::new("slice start must be int"))
        })
        .transpose()?;
    let end_i = end
        .map(|v| {
            v.as_i64()
                .ok_or_else(|| ReshError::new("slice end must be int"))
        })
        .transpose()?;
    let Value::Obj(r) = obj else {
        return Err(ReshError::new("slicing requires list or string"));
    };
    match heap.get(r).cloned() {
        Some(HeapObj::List(items)) => {
            let (a, b) = resolve_slice_bounds(start_i, end_i, inclusive, items.len());
            Ok(Value::Obj(heap.alloc_list(items[a..b].to_vec())?))
        }
        Some(HeapObj::String(s)) => {
            let chars: Vec<char> = s.chars().collect();
            let (a, b) = resolve_slice_bounds(start_i, end_i, inclusive, chars.len());
            let sub: String = chars[a..b].iter().collect();
            Ok(Value::Obj(heap.alloc_string(sub)?))
        }
        _ => Err(ReshError::new("slicing requires list or string")),
    }
}

fn is_higher_order_list_method(recv: Value, method: &str, heap: &Heap) -> bool {
    let Value::Obj(r) = recv else {
        return false;
    };
    matches!(heap.get(r), Some(HeapObj::List(_)))
        && matches!(
            method,
            "map" | "filter" | "reduce" | "any" | "all" | "find" | "sort_by"
        )
}

fn call_higher_order_list_method(
    recv: Value,
    method: &str,
    args: &[Value],
    env: &mut VmEnv<'_>,
) -> Result<Value, ReshError> {
    let Value::Obj(list_ref) = recv else {
        unreachable!();
    };
    let items = match env.heap.get(list_ref) {
        Some(HeapObj::List(v)) => v.clone(),
        _ => unreachable!(),
    };
    match method {
        "map" | "filter" | "any" | "all" | "find" => {
            let cb = args
                .first()
                .copied()
                .ok_or_else(|| ReshError::new(format!("list.{method}: expected callback")))?;
            match method {
                "map" => {
                    let mut out = Vec::with_capacity(items.len());
                    for item in items {
                        out.push(invoke_sync_callable(cb, &[item], env)?);
                    }
                    Ok(Value::Obj(env.heap.alloc_list(out)?))
                }
                "filter" => {
                    let mut out = Vec::new();
                    for item in items {
                        let keep = invoke_sync_callable(cb, &[item], env)?;
                        if keep.as_bool_truthy(env.heap) {
                            out.push(item);
                        }
                    }
                    Ok(Value::Obj(env.heap.alloc_list(out)?))
                }
                "any" => {
                    for item in items {
                        let hit = invoke_sync_callable(cb, &[item], env)?;
                        if hit.as_bool_truthy(env.heap) {
                            return Ok(Value::Bool(true));
                        }
                    }
                    Ok(Value::Bool(false))
                }
                "all" => {
                    for item in items {
                        let ok = invoke_sync_callable(cb, &[item], env)?;
                        if !ok.as_bool_truthy(env.heap) {
                            return Ok(Value::Bool(false));
                        }
                    }
                    Ok(Value::Bool(true))
                }
                "find" => {
                    for item in items {
                        let hit = invoke_sync_callable(cb, &[item], env)?;
                        if hit.as_bool_truthy(env.heap) {
                            return Ok(item);
                        }
                    }
                    Ok(Value::Null)
                }
                _ => unreachable!(),
            }
        }
        "reduce" => {
            if args.len() != 2 {
                return Err(ReshError::new("list.reduce: expected (init, fn)"));
            }
            let mut acc = args[0];
            let cb = args[1];
            for item in items {
                acc = invoke_sync_callable(cb, &[acc, item], env)?;
            }
            Ok(acc)
        }
        "sort_by" => {
            let cb = args
                .first()
                .copied()
                .ok_or_else(|| ReshError::new("list.sort_by: expected key fn"))?;
            let mut keyed = Vec::with_capacity(items.len());
            for item in items {
                let key = invoke_sync_callable(cb, &[item], env)?;
                keyed.push((key, item));
            }
            let mut sort_err = None;
            keyed.sort_by(|(ka, _), (kb, _)| match compare_values(*ka, *kb, env.heap) {
                Ok(ord) => ord,
                Err(e) => {
                    if sort_err.is_none() {
                        sort_err = Some(e);
                    }
                    std::cmp::Ordering::Equal
                }
            });
            if let Some(e) = sort_err {
                return Err(e);
            }
            let sorted: Vec<Value> = keyed.into_iter().map(|(_, v)| v).collect();
            if let Some(HeapObj::List(v)) = env.heap.get_mut(list_ref) {
                *v = sorted;
            }
            Ok(Value::Obj(list_ref))
        }
        _ => unreachable!(),
    }
}

pub fn invoke_sync_callable(
    callee: Value,
    args: &[Value],
    env: &mut VmEnv<'_>,
) -> Result<Value, ReshError> {
    match callee {
        Value::Builtin(id) => {
            let (v, _) = call_builtin(id, args, env)?;
            Ok(v)
        }
        Value::Obj(c_ref) if matches!(env.heap.get(c_ref), Some(HeapObj::Closure(_))) => {
            let fid = env.scheduler.alloc_id();
            let mut sub_fiber =
                new_fiber_for_closure(fid, "<callback>".to_owned(), c_ref, args, env.heap)?;
            match run_fiber_steps(&mut sub_fiber, env.host.frame_budget(), env)? {
                StepOutcome::Finished(v) => Ok(v),
                StepOutcome::Yielded(_) => Err(ReshError::new(
                    "wait_ms/wait_ticks cannot be called inside synchronous callback",
                )),
            }
        }
        _ => Err(ReshError::new("callback is not callable")),
    }
}

fn exec_shell_statement(
    raw: &str,
    capture_only: bool,
    fiber: &Fiber,
    stack_base: usize,
    env: &mut VmEnv<'_>,
) -> Result<String, ReshError> {
    let expanded = interpolate_shell_line(raw, fiber, stack_base, env)?;
    let pipelines = parse_shell_chains(&expanded)?;
    let mut collected_all = Vec::new();

    for pipe in pipelines {
        let should_run = match pipe.link {
            ChainLink::Start | ChainLink::Seq => true,
            ChainLink::And => *env.last_status == 0,
            ChainLink::Or => *env.last_status != 0,
        };
        if !should_run {
            continue;
        }

        let need_capture = capture_only || !pipe.filters.is_empty() || pipe.redirect.is_some();
        let (ok, mut lines) = dispatch_single_shell_cmd(&pipe.command, need_capture, env)?;
        *env.last_status = if ok { 0 } else { 1 };

        if !pipe.filters.is_empty() {
            for filter in &pipe.filters {
                lines = apply_stream_filter(lines, filter)?;
            }
        }

        if let Some(redir) = pipe.redirect {
            let mut body = lines.join("\n");
            if !body.is_empty() {
                body.push('\n');
            }
            env.host.write_sandbox_file(&redir.path, &body, redir.append)?;
        } else if capture_only {
            collected_all.extend(lines);
        } else if !pipe.filters.is_empty() {
            for l in lines {
                env.host.print_console(&l);
            }
        }
    }

    Ok(collected_all.join("\n"))
}

fn dispatch_single_shell_cmd(
    cmd: &str,
    capture_only: bool,
    env: &mut VmEnv<'_>,
) -> Result<(bool, Vec<String>), ReshError> {
    let words = split_shell_words(cmd);
    let Some(head) = words.first() else {
        return Ok((true, Vec::new()));
    };

    // Check `resh <file> [args...]`
    if head.eq_ignore_ascii_case("resh") {
        if words.len() < 2 {
            return Err(ReshError::new("usage: resh <file> [args...]"));
        }
        let path = &words[1];
        let args = words[2..].to_vec();
        match (env.run_script_cb)(env.host, path, &args) {
            Ok(_) => return Ok((true, Vec::new())),
            Err(e) => {
                if capture_only {
                    return Ok((false, vec![e.to_string()]));
                }
                return Err(e);
            }
        }
    }

    // Check user-defined `define` / `define +cmd` functions
    if let Some(def) = env.defines.get(head).cloned() {
        let mut call_args = Vec::with_capacity(words.len() - 1);
        for w in &words[1..] {
            call_args.push(parse_shell_arg_value(w, env.heap)?);
        }
        if def.is_stroke && env.scheduler.fibers.len() < MAX_ACTIVE_FIBERS {
            let val = invoke_sync_callable(Value::Obj(def.closure), &call_args, env)?;
            let _ = val;
            return Ok((true, Vec::new()));
        }
        if !def.is_stroke {
            let fid = env.scheduler.alloc_id();
            let mut sub_fiber = new_fiber_for_closure(
                fid,
                head.clone(),
                def.closure,
                &call_args,
                env.heap,
            )?;
            match run_fiber_steps(&mut sub_fiber, env.host.frame_budget(), env)? {
                StepOutcome::Finished(_) => return Ok((true, Vec::new())),
                StepOutcome::Yielded(_) => {
                    if env.scheduler.fibers.len() >= MAX_ACTIVE_FIBERS {
                        return Err(ReshError::new("maximum active fibers exceeded"));
                    }
                    env.scheduler.fibers.push(sub_fiber);
                    return Ok((true, Vec::new()));
                }
            }
        }
    }

    if capture_only {
        Ok(env.host.exec_console_captured(cmd))
    } else {
        let (ok, lines) = env.host.exec_console_captured(cmd);
        for l in &lines {
            env.host.print_console(l);
        }
        Ok((ok, lines))
    }
}

fn parse_shell_arg_value(raw: &str, heap: &mut Heap) -> Result<Value, ReshError> {
    if raw == "true" {
        return Ok(Value::Bool(true));
    }
    if raw == "false" {
        return Ok(Value::Bool(false));
    }
    if raw == "null" {
        return Ok(Value::Null);
    }
    if let Ok(n) = raw.parse::<i64>() {
        return Ok(Value::Int(n));
    }
    if let Ok(f) = raw.parse::<f64>() {
        return Ok(Value::Float(f));
    }
    Ok(Value::Obj(heap.alloc_string(raw)?))
}

fn interpolate_shell_line(
    raw: &str,
    fiber: &Fiber,
    stack_base: usize,
    env: &mut VmEnv<'_>,
) -> Result<String, ReshError> {
    let chunks = split_raw_vs_interp_chunks(raw);
    let mut out = String::new();
    for chunk in chunks {
        match chunk {
            ShellChunk::RawSingleQuoted(s) => {
                out.push('\'');
                out.push_str(&s);
                out.push('\'');
            }
            ShellChunk::UnquotedOrDouble(seg) => {
                out.push_str(&expand_interp_segment(&seg, fiber, stack_base, env)?);
            }
        }
    }
    Ok(out)
}

fn push_shell_interp(out: &mut String, text: &str, in_double: bool) {
    if !in_double {
        out.push_str(text);
        return;
    }
    for ch in text.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn expand_interp_segment(
    seg: &str,
    fiber: &Fiber,
    stack_base: usize,
    env: &mut VmEnv<'_>,
) -> Result<String, ReshError> {
    let bytes = seg.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    let mut in_double = false;
    while i < bytes.len() {
        if bytes[i] == b'\\' && bytes.get(i + 1) == Some(&b'$') {
            out.push('$');
            i += 2;
            continue;
        }
        if bytes[i] == b'\\' && in_double && i + 1 < bytes.len() {
            out.push('\\');
            let ch = seg[i + 1..].chars().next().unwrap();
            out.push(ch);
            i += 1 + ch.len_utf8();
            continue;
        }
        if bytes[i] == b'"' {
            in_double = !in_double;
            out.push('"');
            i += 1;
            continue;
        }
        if bytes[i] == b'$' {
            if bytes.get(i + 1) == Some(&b'{') {
                let mut cur = i + 2;
                let mut depth = 1i32;
                let mut in_q: Option<u8> = None;
                let start = cur;
                while cur < bytes.len() {
                    let b = bytes[cur];
                    if let Some(q) = in_q {
                        if b == b'\\' && cur + 1 < bytes.len() {
                            cur += 2;
                            continue;
                        }
                        if b == q {
                            in_q = None;
                        }
                    } else {
                        match b {
                            b'\'' | b'"' | b'`' => in_q = Some(b),
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    cur += 1;
                }
                if depth == 0 {
                    let inner = &seg[start..cur];
                    let (expr_src, fmt) = super::lexer::split_interp_format(inner);
                    let val = eval_inline_expr(&expr_src, fiber, stack_base, env)?;
                    let formatted = match fmt {
                        Some(spec) => format_with_spec(val, &spec, env.heap)?,
                        None => env.heap.format_value(val),
                    };
                    push_shell_interp(&mut out, &formatted, in_double);
                    i = cur + 1;
                    continue;
                }
            }
            if bytes.get(i + 1) == Some(&b'(') {
                let mut cur = i + 2;
                let mut depth = 1i32;
                let mut in_q: Option<u8> = None;
                let start = cur;
                while cur < bytes.len() {
                    let b = bytes[cur];
                    if let Some(q) = in_q {
                        if b == b'\\' && cur + 1 < bytes.len() {
                            cur += 2;
                            continue;
                        }
                        if b == q {
                            in_q = None;
                        }
                    } else {
                        match b {
                            b'\'' | b'"' | b'`' => in_q = Some(b),
                            b'(' => depth += 1,
                            b')' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    cur += 1;
                }
                if depth == 0 {
                    let cmd = &seg[start..cur];
                    let cap = exec_shell_statement(cmd, true, fiber, stack_base, env)?;
                    push_shell_interp(
                        &mut out,
                        cap.trim_end_matches(&['\r', '\n'][..]),
                        in_double,
                    );
                    i = cur + 1;
                    continue;
                }
            }
            if let Some((expr_str, next_i)) = scan_dollar_path(seg, i) {
                let val = eval_inline_expr(&expr_str, fiber, stack_base, env)?;
                push_shell_interp(&mut out, &env.heap.format_value(val), in_double);
                i = next_i;
                continue;
            }
        }
        let ch = seg[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

fn scan_dollar_path(seg: &str, i: usize) -> Option<(String, usize)> {
    let bytes = seg.as_bytes();
    let next = *bytes.get(i + 1)?;
    if matches!(next, b'#' | b'@' | b'*' | b'?') {
        return Some((format!("${}", next as char), i + 2));
    }
    if next.is_ascii_digit() {
        let mut end = i + 2;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        return Some((seg[i..end].to_owned(), end));
    }
    if !(next.is_ascii_alphabetic() || next == b'_') {
        return None;
    }
    let mut end = i + 2;
    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
        end += 1;
    }
    while end + 1 < bytes.len()
        && bytes[end] == b'.'
        && (bytes[end + 1].is_ascii_alphabetic() || bytes[end + 1] == b'_')
    {
        end += 1;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
    }
    Some((seg[i..end].to_owned(), end))
}

fn eval_inline_expr(
    src: &str,
    fiber: &Fiber,
    stack_base: usize,
    env: &mut VmEnv<'_>,
) -> Result<Value, ReshError> {
    let saved_locals = std::mem::take(&mut env.active_locals);
    let mut frame_locals = saved_locals.clone();
    if let Some(frame) = fiber.frames.last()
        && let Some(HeapObj::Closure(c)) = env.heap.get(frame.closure)
    {
        for (slot_idx, name) in c.proto.slot_names.iter().enumerate() {
            if !name.is_empty()
                && !name.starts_with("__")
                && let Some(&val) = fiber.stack.get(stack_base + slot_idx)
            {
                frame_locals.push((name.clone(), val));
            }
        }
    }
    env.active_locals = frame_locals;

    let res = if let Some(var_name) = src.strip_prefix('$')
        && !var_name.contains('.')
        && !var_name.contains('[')
    {
        resolve_dollar(var_name, env)
    } else {
        let ast = super::parser::parse_expr_str(src)?;
        let proto = super::bytecode::compile_expr_chunk(&ast)?;
        let c_ref = env.heap.alloc_closure(ObjClosure {
            proto,
            upvalues: Vec::new(),
        })?;
        let fid = env.scheduler.alloc_id();
        let mut sub_fiber =
            new_fiber_for_closure(fid, "<interp>".to_owned(), c_ref, &[], env.heap)?;
        match run_fiber_steps(&mut sub_fiber, env.host.frame_budget(), env)? {
            StepOutcome::Finished(v) => Ok(v),
            StepOutcome::Yielded(_) => Err(ReshError::new("cannot wait inside string interpolation")),
        }
    };

    env.active_locals = saved_locals;
    res
}

