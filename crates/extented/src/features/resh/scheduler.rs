//! Coroutine fiber scheduler, timers (`after`, `every`), and game event subscriptions (`on`, `off`).

use std::collections::HashMap;

use super::process::PendingAsyncProcess;
use super::value::{GcRef, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaitCondition {
    Ready,
    WaitUntilMs(u64),
    WaitUntilTick(i64),
}

#[derive(Clone, Debug)]
pub struct CallFrame {
    pub closure: GcRef,
    pub ip: usize,
    pub stack_base: usize,
    pub try_handlers: Vec<TryHandler>,
}

#[derive(Clone, Copy, Debug)]
pub struct TryHandler {
    pub frame_depth: usize,
    pub stack_len: usize,
    pub catch_ip: usize,
}

#[derive(Clone, Debug)]
pub struct Fiber {
    pub id: u64,
    pub name: String,
    pub wait: WaitCondition,
    pub stack: Vec<Value>,
    pub frames: Vec<CallFrame>,
    pub open_upvalues: Vec<GcRef>,
}

#[derive(Clone, Debug)]
pub struct TimerTask {
    pub id: u64,
    pub label: String,
    pub interval_ms: u64,
    pub next_fire_ms: u64,
    pub periodic: bool,
    pub callback: GcRef,
}

#[derive(Clone, Debug)]
pub struct EventSubscription {
    pub id: u64,
    pub event_name: String,
    pub callback: GcRef,
}

#[derive(Clone, Debug)]
pub struct QueuedEvent {
    pub name: String,
    pub payload: Vec<(String, Value)>,
}

#[derive(Clone, Debug)]
pub struct TaskSummary {
    pub id: u64,
    pub kind: &'static str,
    pub label: String,
}

pub const MAX_ACTIVE_FIBERS: usize = 64;
pub const MAX_TIMERS: usize = 128;
pub const MAX_EVENT_SUBS: usize = 128;

pub struct Scheduler {
    next_id: u64,
    pub fibers: Vec<Fiber>,
    pub timers: Vec<TimerTask>,
    pub subs: Vec<EventSubscription>,
    pub pending_procs: Vec<PendingAsyncProcess>,
    pub event_queue: Vec<QueuedEvent>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            fibers: Vec::new(),
            timers: Vec::new(),
            subs: Vec::new(),
            pending_procs: Vec::new(),
            event_queue: Vec::new(),
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn cancel_id(&mut self, id: u64) -> bool {
        let f_before = self.fibers.len();
        self.fibers.retain(|f| f.id != id);
        let t_before = self.timers.len();
        self.timers.retain(|t| t.id != id);
        let s_before = self.subs.len();
        self.subs.retain(|s| s.id != id);
        let p_before = self.pending_procs.len();
        self.pending_procs.retain(|p| p.id != id);
        self.fibers.len() != f_before
            || self.timers.len() != t_before
            || self.subs.len() != s_before
            || self.pending_procs.len() != p_before
    }

    pub fn kill_all(&mut self) -> usize {
        let count = self.fibers.len()
            + self.timers.len()
            + self.subs.len()
            + self.pending_procs.len();
        self.fibers.clear();
        self.timers.clear();
        self.subs.clear();
        self.pending_procs.clear();
        self.event_queue.clear();
        count
    }

    pub fn push_event(&mut self, name: impl Into<String>, payload: HashMap<String, Value>) {
        if self.event_queue.len() >= 256 {
            self.event_queue.remove(0);
        }
        self.event_queue.push(QueuedEvent {
            name: name.into(),
            payload: payload.into_iter().collect(),
        });
    }

    pub fn list_tasks(&self) -> Vec<TaskSummary> {
        let mut out = Vec::new();
        for f in &self.fibers {
            let status = match f.wait {
                WaitCondition::Ready => "ready".to_owned(),
                WaitCondition::WaitUntilMs(t) => format!("wait_ms({t})"),
                WaitCondition::WaitUntilTick(t) => format!("wait_tick({t})"),
            };
            out.push(TaskSummary {
                id: f.id,
                kind: "fiber",
                label: format!("{} [{}]", f.name, status),
            });
        }
        for t in &self.timers {
            out.push(TaskSummary {
                id: t.id,
                kind: if t.periodic { "every" } else { "after" },
                label: format!("{} ({} ms)", t.label, t.interval_ms),
            });
        }
        for s in &self.subs {
            out.push(TaskSummary {
                id: s.id,
                kind: "on",
                label: s.event_name.clone(),
            });
        }
        for p in &self.pending_procs {
            out.push(TaskSummary {
                id: p.id,
                kind: "run_async",
                label: p.cmd_label.clone(),
            });
        }
        out
    }

    pub fn collect_gc_roots(&self, root_vals: &mut Vec<Value>, root_refs: &mut Vec<GcRef>) {
        for f in &self.fibers {
            root_vals.extend_from_slice(&f.stack);
            root_refs.extend_from_slice(&f.open_upvalues);
            for cf in &f.frames {
                root_refs.push(cf.closure);
            }
        }
        for t in &self.timers {
            root_refs.push(t.callback);
        }
        for s in &self.subs {
            root_refs.push(s.callback);
        }
        for p in &self.pending_procs {
            root_refs.push(p.callback);
        }
        for ev in &self.event_queue {
            for (_, v) in &ev.payload {
                root_vals.push(*v);
            }
        }
    }
}
