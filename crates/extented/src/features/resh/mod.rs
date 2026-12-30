//! ReShell (`.resh`) scripting language, inline shell, VM, GC, and state bridge.

pub mod algebra;
pub mod ast;
pub mod bytecode;
pub mod gc;
pub mod lexer;
pub mod parser;
pub mod process;
pub mod scheduler;
pub mod shell;
pub mod state_bridge;
pub mod types;
pub mod value;
pub mod vm;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;

use bytecode::{
    BytecodeLruCache, FunctionProto, compile_expr_chunk, compile_program, decode_rshb, encode_rshb,
    hex_hash, is_rshb_bytecode, sha256,
};
use gc::Heap;
use parser::{parse_interp_template_expr, parse_program};
use scheduler::{MAX_ACTIVE_FIBERS, Scheduler, TaskSummary, WaitCondition};
use shell::{contains_reshell_syntax, is_script_statement_line, split_shell_words};
use state_bridge::ReShellHost;
use value::{GcRef, ObjClosure, ReshError, Value};
use vm::{DefineEntry, StepOutcome, VmEnv, new_fiber_for_closure, run_fiber_steps};

pub struct ReShellRuntime {
    pub heap: Heap,
    pub scheduler: Scheduler,
    pub mem_cache: BytecodeLruCache,
    pub public_vars: HashMap<String, Value>,
    pub defines: HashMap<String, DefineEntry>,
    pub last_status: i32,
    pub rng_state: u64,
}

impl Default for ReShellRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ReShellRuntime {
    pub fn new() -> Self {
        Self {
            heap: Heap::new(),
            scheduler: Scheduler::new(),
            mem_cache: BytecodeLruCache::new(128),
            public_vars: HashMap::new(),
            defines: HashMap::new(),
            last_status: 0,
            rng_state: 0x517C_C1B7_2722_0A95,
        }
    }

    pub fn has_define(&self, name: &str) -> Option<&DefineEntry> {
        self.defines.get(name)
    }

    /// Intercepts an F1 console or bind line when ReShell is enabled.
    /// Returns `true` if handled by ReShell (skipping vanilla `Console::execute_line_direct_stroked`).
    pub fn execute_console_line(
        &mut self,
        host: &mut dyn ReShellHost,
        stroke: bool,
        line: &str,
    ) -> bool {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("mc;") {
            return false;
        }

        let words = split_shell_words(trimmed);
        let head = words.first().map(String::as_str).unwrap_or("");
        let is_define_call = self.defines.contains_key(head);
        let is_stroke_define = self.defines.get(head).is_some_and(|d| d.is_stroke);
        let has_reshell = contains_reshell_syntax(trimmed) || is_define_call;
        if !has_reshell {
            return false;
        }

        if !stroke {
            // Release events only re-run stroke `+define` bindings; regular inline lines already ran on press.
            if is_stroke_define {
                let _ = self.exec_define_call(host, head, &words[1..], false);
            }
            return true;
        }

        if is_define_call && !trimmed.contains('|') && !trimmed.contains("&&") && !trimmed.contains("||") && !trimmed.contains('>') {
            if let Err(err) = self.exec_define_call(host, head, &words[1..], true) {
                host.print_console(&format!("[reshell] {err}"));
                self.last_status = 1;
            }
            return true;
        }

        if let Err(err) = self.eval_inline_line(host, trimmed) {
            host.print_console(&format!("[reshell] {err}"));
            self.last_status = 1;
        }
        true
    }

    pub fn eval_inline_line(
        &mut self,
        host: &mut dyn ReShellHost,
        line: &str,
    ) -> Result<Value, ReshError> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Ok(Value::Null);
        }

        let is_script = is_script_statement_line(trimmed)
            || trimmed.ends_with(';')
            || trimmed.ends_with('}');
        let proto = if is_script {
            self.compile_cached(trimmed.as_bytes(), "<inline>", host, false)?
        } else {
            // Wrap inline shell line in a single `ShellCmd` statement so `&&`, `||`, `|`, `>`, `$(...)`, `$var` all work uniformly.
            let stmt = ast::Stmt {
                line: 1,
                col: 1,
                kind: ast::StmtKind::ShellCmd(trimmed.to_owned()),
            };
            Rc::new((*compile_program(&[stmt], "<inline>")?).clone())
        };
        self.exec_proto(host, proto, &[], true, "<inline>")
    }

    /// Evaluates a label/text template containing `$var` or `${expr}` using the in-memory bytecode cache.
    pub fn eval_interp_text(
        &mut self,
        host: &mut dyn ReShellHost,
        template: &str,
    ) -> Result<String, ReshError> {
        if !template.contains('$') {
            return Ok(template.to_owned());
        }
        let mut tagged = Vec::with_capacity(7 + template.len());
        tagged.extend_from_slice(b"INTERP:");
        tagged.extend_from_slice(template.as_bytes());
        let key = sha256(&tagged);
        let proto = if let Some(hit) = self.mem_cache.get(&key) {
            hit
        } else {
            let expr = parse_interp_template_expr(template)?;
            let compiled = compile_expr_chunk(&expr)?;
            self.mem_cache.insert(key, compiled.clone());
            compiled
        };
        let val = self.exec_proto(host, proto, &[], true, "<interp>")?;
        Ok(self.heap.format_value(val))
    }

    pub fn run_script(
        &mut self,
        host: &mut dyn ReShellHost,
        path: &str,
        args: &[String],
    ) -> Result<Value, ReshError> {
        let bytes = host
            .read_script_file(path)
            .ok_or_else(|| ReshError::new(format!("resh: failed to open '{path}'")))?;
        let proto = if is_rshb_bytecode(&bytes) {
            let (p, _) = decode_rshb(&bytes)?;
            p
        } else {
            let cache_en = host.cache_enabled();
            self.compile_cached(&bytes, path, host, cache_en)?
        };
        self.exec_proto(host, proto, args, true, path)
    }

    pub fn compile_to_rshb(source: &str, module_name: &str) -> Result<Vec<u8>, ReshError> {
        let stmts = parse_program(source)?;
        let proto = compile_program(&stmts, module_name)?;
        let hash = sha256(source.as_bytes());
        Ok(encode_rshb(&proto, hash))
    }

    fn compile_cached(
        &mut self,
        bytes: &[u8],
        name: &str,
        host: &mut dyn ReShellHost,
        use_disk_cache: bool,
    ) -> Result<Rc<FunctionProto>, ReshError> {
        let source_hash = sha256(bytes);
        if let Some(hit) = self.mem_cache.get(&source_hash) {
            return Ok(hit);
        }

        let cache_file = format!("{}.rshb", hex_hash(&source_hash));
        if use_disk_cache
            && let Some(cached_bytes) = host.read_cache_file(&cache_file)
            && let Ok((proto, cached_hash)) = decode_rshb(&cached_bytes)
            && cached_hash == source_hash
        {
            self.mem_cache.insert(source_hash, proto.clone());
            return Ok(proto);
        }

        let source = std::str::from_utf8(bytes)
            .map_err(|_| ReshError::new(format!("resh: '{name}' is not valid UTF-8")))?;
        let stmts = parse_program(source)?;
        let proto = compile_program(&stmts, name)?;
        self.mem_cache.insert(source_hash, proto.clone());
        if use_disk_cache {
            let encoded = encode_rshb(&proto, source_hash);
            host.write_cache_file(&cache_file, &encoded);
        }
        Ok(proto)
    }

    fn exec_define_call(
        &mut self,
        host: &mut dyn ReShellHost,
        name: &str,
        raw_args: &[String],
        stroke: bool,
    ) -> Result<Value, ReshError> {
        let Some(entry) = self.defines.get(name).cloned() else {
            return Err(ReshError::new(format!("undefined command '{name}'")));
        };
        let mut args = Vec::with_capacity(raw_args.len());
        for a in raw_args {
            if a == "true" {
                args.push(Value::Bool(true));
            } else if a == "false" {
                args.push(Value::Bool(false));
            } else if a == "null" {
                args.push(Value::Null);
            } else if let Ok(n) = a.parse::<i64>() {
                args.push(Value::Int(n));
            } else if let Ok(f) = a.parse::<f64>() {
                args.push(Value::Float(f));
            } else {
                args.push(Value::Obj(self.heap.alloc_string(a)?));
            }
        }
        let fid = self.scheduler.alloc_id();
        let mut fiber =
            new_fiber_for_closure(fid, name.to_owned(), entry.closure, &args, &mut self.heap)?;
        self.run_fiber_with_env(host, &mut fiber, &[], stroke)
    }

    fn exec_proto(
        &mut self,
        host: &mut dyn ReShellHost,
        proto: Rc<FunctionProto>,
        args: &[String],
        stroke: bool,
        name: &str,
    ) -> Result<Value, ReshError> {
        let c_ref = self.heap.alloc_closure(ObjClosure {
            proto,
            upvalues: Vec::new(),
        })?;
        let fid = self.scheduler.alloc_id();
        let mut fiber =
            new_fiber_for_closure(fid, name.to_owned(), c_ref, &[], &mut self.heap)?;
        self.run_fiber_with_env(host, &mut fiber, args, stroke)
    }

    fn run_fiber_with_env(
        &mut self,
        host: &mut dyn ReShellHost,
        fiber: &mut scheduler::Fiber,
        script_args: &[String],
        stroke: bool,
    ) -> Result<Value, ReshError> {
        let budget = host.frame_budget();
        let mut runner = |h: &mut dyn ReShellHost, path: &str, args: &[String]| -> Result<Value, ReshError> {
            let bytes = h
                .read_script_file(path)
                .ok_or_else(|| ReshError::new(format!("resh: failed to open '{path}'")))?;
            let proto = if is_rshb_bytecode(&bytes) {
                decode_rshb(&bytes)?.0
            } else {
                let s = std::str::from_utf8(&bytes)
                    .map_err(|_| ReshError::new(format!("resh: '{path}' is not valid UTF-8")))?;
                let stmts = parse_program(s)?;
                compile_program(&stmts, path)?
            };
            // Nested synchronous `resh` executes immediately in a fresh sub-heap call? No, share runtime via recursion-safe helper:
            let _ = proto;
            let _ = args;
            Err(ReshError::new("nested resh call"))
        };
        let _ = &mut runner;
        // Use a small trampoline to support nested `resh "other.resh"` calls cleanly without double-borrowing `self`.
        self.run_fiber_trampoline(host, fiber, script_args, stroke, budget)
    }

    fn run_fiber_trampoline(
        &mut self,
        host: &mut dyn ReShellHost,
        fiber: &mut scheduler::Fiber,
        script_args: &[String],
        stroke: bool,
        budget: usize,
    ) -> Result<Value, ReshError> {
        let mut pending_nested: Option<Result<Value, ReshError>> = None;
        let _ = &mut pending_nested;

        // Compile-free nested callback using raw pointer? Never (`unsafe` forbidden!).
        // Instead, `run_script_cb` resolves & compiles to `FunctionProto`, and we keep a tiny queue or execute inline via `VmEnv`!
        let mut nested_requests: Vec<(String, Vec<String>)> = Vec::new();
        let mut nested_cb = |_h: &mut dyn ReShellHost, path: &str, args: &[String]| -> Result<Value, ReshError> {
            nested_requests.push((path.to_owned(), args.to_vec()));
            Ok(Value::Null)
        };

        let outcome = {
            let mut env = VmEnv {
                heap: &mut self.heap,
                scheduler: &mut self.scheduler,
                public_vars: &mut self.public_vars,
                defines: &mut self.defines,
                last_status: &mut self.last_status,
                rng_state: &mut self.rng_state,
                script_args,
                stroke_val: stroke,
                active_locals: Vec::new(),
                host,
                run_script_cb: &mut nested_cb,
            };
            run_fiber_steps(fiber, budget, &mut env)
        };

        for (path, args) in nested_requests {
            self.run_script(host, &path, &args)?;
        }

        match outcome? {
            StepOutcome::Finished(v) => Ok(v),
            StepOutcome::Yielded(_) => {
                if self.scheduler.fibers.len() >= MAX_ACTIVE_FIBERS {
                    return Err(ReshError::new("maximum active fibers exceeded"));
                }
                self.scheduler.fibers.push(fiber.clone());
                Ok(Value::Null)
            }
        }
    }

    pub fn emit_event(&mut self, name: &str, payload: HashMap<String, Value>) {
        self.scheduler.push_event(name, payload);
    }

    pub fn step_frame(&mut self, host: &mut dyn ReShellHost) {
        let now_ms = host.current_time_ms();
        let cur_tick = host.current_tick();

        // 1. Poll completed `run_async` processes
        let mut completed_procs = Vec::new();
        let mut i = 0usize;
        while i < self.scheduler.pending_procs.len() {
            if let Ok(res) = self.scheduler.pending_procs[i].rx.try_recv() {
                let proc_entry = self.scheduler.pending_procs.remove(i);
                completed_procs.push((proc_entry.callback, proc_entry.cmd_label, res));
            } else {
                i += 1;
            }
        }
        for (cb, label, res) in completed_procs {
            if let Ok(map_val) = res.into_map_value(&mut self.heap) {
                let fid = self.scheduler.alloc_id();
                if let Ok(f) = new_fiber_for_closure(fid, format!("async:{label}"), cb, &[map_val], &mut self.heap)
                    && self.scheduler.fibers.len() < MAX_ACTIVE_FIBERS
                {
                    self.scheduler.fibers.push(f);
                }
            }
        }

        // 2. Fire due timers (`after` / `every`)
        let mut fired_timers = Vec::new();
        let mut ti = 0usize;
        while ti < self.scheduler.timers.len() {
            if now_ms >= self.scheduler.timers[ti].next_fire_ms {
                let cb = self.scheduler.timers[ti].callback;
                let label = self.scheduler.timers[ti].label.clone();
                if self.scheduler.timers[ti].periodic {
                    let iv = self.scheduler.timers[ti].interval_ms.max(1);
                    self.scheduler.timers[ti].next_fire_ms = now_ms.saturating_add(iv);
                    ti += 1;
                } else {
                    self.scheduler.timers.remove(ti);
                }
                fired_timers.push((cb, label));
            } else {
                ti += 1;
            }
        }
        for (cb, label) in fired_timers {
            let fid = self.scheduler.alloc_id();
            if let Ok(f) = new_fiber_for_closure(fid, format!("timer:{label}"), cb, &[], &mut self.heap)
                && self.scheduler.fibers.len() < MAX_ACTIVE_FIBERS
            {
                self.scheduler.fibers.push(f);
            }
        }

        // 3. Drain event queue into `on(...)` subscriptions
        let events = std::mem::take(&mut self.scheduler.event_queue);
        for ev in events {
            let subs: Vec<GcRef> = self
                .scheduler
                .subs
                .iter()
                .filter(|s| s.event_name == ev.name)
                .map(|s| s.callback)
                .collect();
            for cb in subs {
                let payload_map: HashMap<String, Value> = ev.payload.iter().cloned().collect();
                let arg_val = if payload_map.is_empty() {
                    None
                } else {
                    self.heap.alloc_map(payload_map).ok().map(Value::Obj)
                };
                let arity = match self.heap.get(cb) {
                    Some(gc::HeapObj::Closure(c)) => c.proto.arity,
                    _ => 0,
                };
                let args: Vec<Value> = if arity > 0 {
                    vec![arg_val.unwrap_or(Value::Null)]
                } else {
                    Vec::new()
                };
                let fid = self.scheduler.alloc_id();
                if let Ok(f) = new_fiber_for_closure(fid, format!("on:{}", ev.name), cb, &args, &mut self.heap)
                    && self.scheduler.fibers.len() < MAX_ACTIVE_FIBERS
                {
                    self.scheduler.fibers.push(f);
                }
            }
        }

        // 4. Wake sleeping fibers and step ready fibers
        for f in &mut self.scheduler.fibers {
            match f.wait {
                WaitCondition::WaitUntilMs(until) if now_ms >= until => {
                    f.wait = WaitCondition::Ready;
                }
                WaitCondition::WaitUntilTick(until) if cur_tick >= until => {
                    f.wait = WaitCondition::Ready;
                }
                _ => {}
            }
        }

        let budget = host.frame_budget();
        let mut active = std::mem::take(&mut self.scheduler.fibers);
        let mut still_running = Vec::with_capacity(active.len());
        for mut fiber in active.drain(..) {
            if fiber.wait != WaitCondition::Ready {
                still_running.push(fiber);
                continue;
            }
            let res = self.run_fiber_trampoline(host, &mut fiber, &[], true, budget);
            match res {
                Ok(_) => {
                    if fiber.wait != WaitCondition::Ready && !fiber.frames.is_empty() {
                        // Already re-pushed by trampoline? Wait: trampoline pushed a clone on Yielded!
                        // Avoid duplicate push by skipping here when trampoline handled Yielded.
                    }
                }
                Err(err) => {
                    host.print_console(&format!("[reshell:{}] {err}", fiber.name));
                }
            }
        }
        // Merge non-ready fibers back without duplicating yielded ones
        let existing_ids: Vec<u64> = self.scheduler.fibers.iter().map(|f| f.id).collect();
        for f in still_running {
            if !existing_ids.contains(&f.id) {
                self.scheduler.fibers.push(f);
            }
        }

        // 5. Run Mark-Sweep GC between ticks when threshold was reached
        if self.heap.gc_requested() {
            self.collect_garbage();
        }
    }

    pub fn collect_garbage(&mut self) -> usize {
        let mut root_vals = Vec::new();
        let mut root_refs = Vec::new();
        for &v in self.public_vars.values() {
            root_vals.push(v);
        }
        for def in self.defines.values() {
            root_refs.push(def.closure);
        }
        self.scheduler.collect_gc_roots(&mut root_vals, &mut root_refs);
        self.heap.collect(&root_vals, &root_refs)
    }

    pub fn ps(&self) -> Vec<TaskSummary> {
        self.scheduler.list_tasks()
    }

    pub fn kill(&mut self, id: u64) -> bool {
        self.scheduler.cancel_id(id)
    }

    pub fn kill_all(&mut self) -> usize {
        self.scheduler.kill_all()
    }

    pub fn vars(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .public_vars
            .iter()
            .map(|(k, &v)| (k.clone(), self.heap.format_repr(v)))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    pub fn define_names(&self) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = self
            .defines
            .iter()
            .map(|(k, v)| (k.clone(), v.is_stroke))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    pub fn gc_stats(&self) -> (usize, usize, usize) {
        (
            self.heap.live_objects(),
            self.heap.bytes_allocated(),
            self.heap.next_gc(),
        )
    }
}
