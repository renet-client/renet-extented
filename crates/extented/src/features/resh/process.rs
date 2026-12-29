//! Sandboxed external process launcher (`run` and `run_async`) for ReShell.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::gc::{Heap, HeapObj};
use super::value::{GcRef, ReshError, Value};

#[derive(Clone, Debug)]
pub struct ProcessResult {
    pub ok: bool,
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl ProcessResult {
    pub fn into_map_value(self, heap: &mut Heap) -> Result<Value, ReshError> {
        let mut map = HashMap::new();
        map.insert("ok".to_owned(), Value::Bool(self.ok));
        map.insert("code".to_owned(), Value::Int(self.code as i64));
        map.insert(
            "stdout".to_owned(),
            Value::Obj(heap.alloc_string(self.stdout)?),
        );
        map.insert(
            "stderr".to_owned(),
            Value::Obj(heap.alloc_string(self.stderr)?),
        );
        Ok(Value::Obj(heap.alloc_map(map)?))
    }
}

pub struct PendingAsyncProcess {
    pub id: u64,
    pub cmd_label: String,
    pub callback: GcRef,
    pub rx: Receiver<ProcessResult>,
}

pub fn parse_run_args(
    args: &[Value],
    heap: &Heap,
    require_callback: bool,
) -> Result<(String, Vec<String>, Option<u64>, Option<String>, Option<GcRef>), ReshError> {
    if args.is_empty() {
        return Err(ReshError::new("run: expected command string"));
    }
    let cmd = match args[0] {
        Value::Obj(r) => heap
            .as_str(r)
            .map(str::to_owned)
            .ok_or_else(|| ReshError::new("run: command must be string"))?,
        _ => return Err(ReshError::new("run: command must be string")),
    };

    let mut proc_args = Vec::new();
    let mut timeout_ms = Some(5_000u64);
    let mut stdin_data = None;
    let mut callback = None;

    let mut idx = 1usize;
    if idx < args.len()
        && let Value::Obj(r) = args[idx]
        && let Some(HeapObj::List(items)) = heap.get(r)
    {
        for &item in items {
            proc_args.push(heap.format_value(item));
        }
        idx += 1;
    }

    if idx < args.len()
        && let Value::Obj(r) = args[idx]
        && let Some(HeapObj::Map(opts)) = heap.get(r)
    {
        if let Some(t) = opts.get("timeout_ms").and_then(|v| v.as_i64()) {
            timeout_ms = Some(t.clamp(50, 60_000) as u64);
        }
        if let Some(&Value::Obj(sr)) = opts.get("stdin")
            && let Some(s) = heap.as_str(sr)
        {
            stdin_data = Some(s.to_owned());
        }
        idx += 1;
    }

    if require_callback {
        let cb_val = args
            .get(idx)
            .copied()
            .ok_or_else(|| ReshError::new("run_async: expected callback function"))?;
        match cb_val {
            Value::Obj(r) if matches!(heap.get(r), Some(HeapObj::Closure(_))) => {
                callback = Some(r);
            }
            _ => return Err(ReshError::new("run_async: callback must be a function")),
        }
    }

    Ok((cmd, proc_args, timeout_ms, stdin_data, callback))
}

pub fn execute_sync(
    cmd: &str,
    args: &[String],
    timeout_ms: Option<u64>,
    stdin_data: Option<&str>,
) -> ProcessResult {
    let mut command = Command::new(cmd);
    command.args(args);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin_data.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(err) => {
            return ProcessResult {
                ok: false,
                code: -1,
                stdout: String::new(),
                stderr: err.to_string(),
            };
        }
    };

    if let Some(input) = stdin_data
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(input.as_bytes());
    }

    let limit = Duration::from_millis(timeout_ms.unwrap_or(5_000));
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => match child.wait_with_output() {
                Ok(out) => {
                    let code = out.status.code().unwrap_or(-1);
                    return ProcessResult {
                        ok: out.status.success(),
                        code,
                        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
                        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
                    };
                }
                Err(err) => {
                    return ProcessResult {
                        ok: false,
                        code: -1,
                        stdout: String::new(),
                        stderr: err.to_string(),
                    };
                }
            },
            Ok(None) => {
                if start.elapsed() >= limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    return ProcessResult {
                        ok: false,
                        code: -1,
                        stdout: String::new(),
                        stderr: format!("process timed out after {} ms", limit.as_millis()),
                    };
                }
                thread::sleep(Duration::from_millis(2));
            }
            Err(err) => {
                return ProcessResult {
                    ok: false,
                    code: -1,
                    stdout: String::new(),
                    stderr: err.to_string(),
                };
            }
        }
    }
}

pub fn spawn_async(
    id: u64,
    cmd: String,
    args: Vec<String>,
    timeout_ms: Option<u64>,
    stdin_data: Option<String>,
    callback: GcRef,
) -> PendingAsyncProcess {
    let cmd_label = if args.is_empty() {
        cmd.clone()
    } else {
        format!("{cmd} {}", args.join(" "))
    };
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = execute_sync(&cmd, &args, timeout_ms, stdin_data.as_deref());
        let _ = tx.send(res);
    });
    PendingAsyncProcess {
        id,
        cmd_label,
        callback,
        rx,
    }
}
