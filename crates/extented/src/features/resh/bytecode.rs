//! Binary bytecode format (`RSHB`), SHA-256 hashing, AST compiler, and LRU cache.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::ast::*;
use super::value::ReshError;

pub const RSHB_MAGIC: [u8; 4] = *b"RSHB";
pub const RSHB_ABI_VERSION: u32 = 1;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Const = 0,
    Null = 1,
    True = 2,
    False = 3,
    Pop = 4,
    Dup = 5,
    GetLocal = 6,
    SetLocal = 7,
    GetUpval = 8,
    SetUpval = 9,
    CloseUpvalue = 10,
    GetGlobal = 11,
    SetGlobal = 12,
    DefPublic = 13,
    DefDefine = 14,
    GetDollar = 15,
    SetDollar = 16,
    BuildList = 17,
    BuildMap = 18,
    GetProp = 19,
    SetProp = 20,
    GetIndex = 21,
    SetIndex = 22,
    Slice = 23,
    Add = 24,
    Sub = 25,
    Mul = 26,
    Div = 27,
    FloorDiv = 28,
    Mod = 29,
    Pow = 30,
    Neg = 31,
    Not = 32,
    BitNot = 33,
    BitAnd = 34,
    BitOr = 35,
    BitXor = 36,
    Shl = 37,
    Shr = 38,
    UShr = 39,
    Eq = 40,
    Ne = 41,
    Lt = 42,
    Le = 43,
    Gt = 44,
    Ge = 45,
    RegexMatch = 46,
    In = 47,
    Jump = 48,
    JumpIfFalse = 49,
    JumpIfFalsePeek = 50,
    JumpIfTruePeek = 51,
    JumpIfNotNullPeek = 52,
    TryPush = 53,
    TryPop = 54,
    Closure = 55,
    Call = 56,
    CallMethod = 57,
    Return = 58,
    Format = 59,
    StrJoin = 60,
    ShellExec = 61,
    ShellCapture = 62,
    ExecIdent = 63,
}

impl Op {
    pub fn from_u8(v: u8) -> Option<Self> {
        if v <= Self::ExecIdent as u8 {
            // Safe exhaustive match over all opcodes 0..=63
            Some(match v {
                0 => Self::Const,
                1 => Self::Null,
                2 => Self::True,
                3 => Self::False,
                4 => Self::Pop,
                5 => Self::Dup,
                6 => Self::GetLocal,
                7 => Self::SetLocal,
                8 => Self::GetUpval,
                9 => Self::SetUpval,
                10 => Self::CloseUpvalue,
                11 => Self::GetGlobal,
                12 => Self::SetGlobal,
                13 => Self::DefPublic,
                14 => Self::DefDefine,
                15 => Self::GetDollar,
                16 => Self::SetDollar,
                17 => Self::BuildList,
                18 => Self::BuildMap,
                19 => Self::GetProp,
                20 => Self::SetProp,
                21 => Self::GetIndex,
                22 => Self::SetIndex,
                23 => Self::Slice,
                24 => Self::Add,
                25 => Self::Sub,
                26 => Self::Mul,
                27 => Self::Div,
                28 => Self::FloorDiv,
                29 => Self::Mod,
                30 => Self::Pow,
                31 => Self::Neg,
                32 => Self::Not,
                33 => Self::BitNot,
                34 => Self::BitAnd,
                35 => Self::BitOr,
                36 => Self::BitXor,
                37 => Self::Shl,
                38 => Self::Shr,
                39 => Self::UShr,
                40 => Self::Eq,
                41 => Self::Ne,
                42 => Self::Lt,
                43 => Self::Le,
                44 => Self::Gt,
                45 => Self::Ge,
                46 => Self::RegexMatch,
                47 => Self::In,
                48 => Self::Jump,
                49 => Self::JumpIfFalse,
                50 => Self::JumpIfFalsePeek,
                51 => Self::JumpIfTruePeek,
                52 => Self::JumpIfNotNullPeek,
                53 => Self::TryPush,
                54 => Self::TryPop,
                55 => Self::Closure,
                56 => Self::Call,
                57 => Self::CallMethod,
                58 => Self::Return,
                59 => Self::Format,
                60 => Self::StrJoin,
                61 => Self::ShellExec,
                62 => Self::ShellCapture,
                63 => Self::ExecIdent,
                _ => return None,
            })
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConstVal {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Proto(Rc<FunctionProto>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpvalueDesc {
    pub is_local: bool,
    pub index: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionProto {
    pub name: String,
    pub arity: u16,
    pub min_arity: u16,
    pub has_rest: bool,
    pub is_stroke: bool,
    pub local_count: u16,
    pub slot_names: Vec<String>,
    pub upvalues: Vec<UpvalueDesc>,
    pub constants: Vec<ConstVal>,
    pub code: Vec<u8>,
    pub debug_locs: Vec<(u32, u32, u32)>,
}

impl FunctionProto {
    pub fn loc_at(&self, ip: usize) -> (u32, u32) {
        let ip = ip as u32;
        let idx = self.debug_locs.partition_point(|&(off, _, _)| off <= ip);
        if idx == 0 {
            (0, 0)
        } else {
            let (_, line, col) = self.debug_locs[idx - 1];
            (line, col)
        }
    }
}

pub fn compile_program(stmts: &[Stmt], module_name: &str) -> Result<Rc<FunctionProto>, ReshError> {
    let mut comp = Compiler::new(module_name, 0, 0, false, false);
    for (idx, stmt) in stmts.iter().enumerate() {
        let is_last = idx + 1 == stmts.len();
        comp.compile_stmt(stmt, is_last)?;
    }
    if stmts.is_empty() || !matches!(stmts.last().map(|s| &s.kind), Some(StmtKind::Expr(_) | StmtKind::Return(_))) {
        comp.emit_op(Op::Null, 0, 0);
    }
    comp.emit_op(Op::Return, 0, 0);
    Ok(Rc::new(comp.finish()))
}

pub fn compile_expr_chunk(expr: &Expr) -> Result<Rc<FunctionProto>, ReshError> {
    let mut comp = Compiler::new("<expr>", 0, 0, false, false);
    comp.compile_expr(expr)?;
    comp.emit_op(Op::Return, expr.line, expr.col);
    Ok(Rc::new(comp.finish()))
}

#[derive(Clone, Debug)]
struct LocalSlot {
    name: String,
    depth: u32,
    is_const: bool,
    is_captured: bool,
}

#[derive(Clone, Debug)]
struct LoopCtx {
    scope_depth: u32,
    break_jumps: Vec<usize>,
    continue_jumps: Vec<usize>,
}

struct Compiler {
    name: String,
    arity: u16,
    min_arity: u16,
    has_rest: bool,
    is_stroke: bool,
    locals: Vec<LocalSlot>,
    slot_names: Vec<String>,
    max_locals: u16,
    scope_depth: u32,
    upvalues: Vec<UpvalueDesc>,
    constants: Vec<ConstVal>,
    code: Vec<u8>,
    debug_locs: Vec<(u32, u32, u32)>,
    loops: Vec<LoopCtx>,
    parent: Option<Box<Compiler>>,
}

impl Compiler {
    fn new(name: &str, arity: u16, min_arity: u16, has_rest: bool, is_stroke: bool) -> Self {
        Self {
            name: name.to_owned(),
            arity,
            min_arity,
            has_rest,
            is_stroke,
            locals: Vec::new(),
            slot_names: Vec::new(),
            max_locals: arity,
            scope_depth: 0,
            upvalues: Vec::new(),
            constants: Vec::new(),
            code: Vec::new(),
            debug_locs: Vec::new(),
            loops: Vec::new(),
            parent: None,
        }
    }

    fn finish(self) -> FunctionProto {
        FunctionProto {
            name: self.name,
            arity: self.arity,
            min_arity: self.min_arity,
            has_rest: self.has_rest,
            is_stroke: self.is_stroke,
            local_count: self.max_locals.max(self.locals.len() as u16),
            slot_names: self.slot_names,
            upvalues: self.upvalues,
            constants: self.constants,
            code: self.code,
            debug_locs: self.debug_locs,
        }
    }

    fn emit_u8(&mut self, b: u8) {
        self.code.push(b);
    }

    fn emit_u16(&mut self, v: u16) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    fn emit_i32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    fn emit_op(&mut self, op: Op, line: u32, col: u32) {
        let ip = self.code.len() as u32;
        if line > 0 && self.debug_locs.last().is_none_or(|&(_, l, c)| l != line || c != col) {
            self.debug_locs.push((ip, line, col));
        }
        self.emit_u8(op as u8);
    }

    fn emit_jump(&mut self, op: Op, line: u32, col: u32) -> usize {
        self.emit_op(op, line, col);
        let patch_at = self.code.len();
        self.emit_i32(0);
        patch_at
    }

    fn patch_jump(&mut self, patch_at: usize) {
        let target = self.code.len();
        let rel = (target as isize) - ((patch_at + 4) as isize);
        let bytes = (rel as i32).to_le_bytes();
        self.code[patch_at..patch_at + 4].copy_from_slice(&bytes);
    }

    fn patch_jump_to(&mut self, patch_at: usize, target: usize) {
        let rel = (target as isize) - ((patch_at + 4) as isize);
        let bytes = (rel as i32).to_le_bytes();
        self.code[patch_at..patch_at + 4].copy_from_slice(&bytes);
    }

    fn add_const(&mut self, val: ConstVal) -> Result<u16, ReshError> {
        if let Some(pos) = self.constants.iter().position(|c| c == &val) {
            return u16::try_from(pos).map_err(|_| ReshError::new("constant pool overflow"));
        }
        let idx = self.constants.len();
        self.constants.push(val);
        u16::try_from(idx).map_err(|_| ReshError::new("constant pool overflow"))
    }

    fn add_str_const(&mut self, s: &str) -> Result<u16, ReshError> {
        self.add_const(ConstVal::Str(s.to_owned()))
    }

    fn declare_local(&mut self, name: String, is_const: bool) -> Result<u16, ReshError> {
        let idx = self.locals.len();
        let slot = u16::try_from(idx).map_err(|_| ReshError::new("too many local variables"))?;
        if self.slot_names.len() <= idx {
            self.slot_names.resize(idx + 1, String::new());
        }
        self.slot_names[idx] = name.clone();
        self.locals.push(LocalSlot {
            name,
            depth: self.scope_depth,
            is_const,
            is_captured: false,
        });
        self.max_locals = self.max_locals.max(self.locals.len() as u16);
        Ok(slot)
    }

    fn resolve_local(&self, name: &str) -> Option<(u16, bool)> {
        for (i, l) in self.locals.iter().enumerate().rev() {
            if l.name == name {
                return Some((i as u16, l.is_const));
            }
        }
        None
    }

    fn resolve_upvalue(&mut self, name: &str) -> Option<(u16, bool)> {
        let parent = self.parent.as_deref_mut()?;
        if let Some((idx, is_const)) = parent.resolve_local(name) {
            parent.locals[idx as usize].is_captured = true;
            let uv_idx = self.add_upvalue(true, idx);
            return Some((uv_idx, is_const));
        }
        if let Some((up_idx, is_const)) = parent.resolve_upvalue(name) {
            let uv_idx = self.add_upvalue(false, up_idx);
            return Some((uv_idx, is_const));
        }
        None
    }

    fn add_upvalue(&mut self, is_local: bool, index: u16) -> u16 {
        if let Some(pos) = self
            .upvalues
            .iter()
            .position(|u| u.is_local == is_local && u.index == index)
        {
            return pos as u16;
        }
        let idx = self.upvalues.len() as u16;
        self.upvalues.push(UpvalueDesc { is_local, index });
        idx
    }

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self, line: u32, col: u32) {
        self.scope_depth -= 1;
        while let Some(last) = self.locals.last() {
            if last.depth <= self.scope_depth {
                break;
            }
            let idx = (self.locals.len() - 1) as u16;
            let captured = last.is_captured;
            self.locals.pop();
            if captured {
                self.emit_op(Op::CloseUpvalue, line, col);
                self.emit_u16(idx);
            }
        }
    }

    fn close_locals_down_to(&mut self, target_depth: u32, line: u32, col: u32) {
        let to_close: Vec<u16> = self
            .locals
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, l)| l.depth > target_depth)
            .filter(|(_, l)| l.is_captured)
            .map(|(idx, _)| idx as u16)
            .collect();
        for idx in to_close {
            self.emit_op(Op::CloseUpvalue, line, col);
            self.emit_u16(idx);
        }
    }

    fn compile_block(&mut self, stmts: &[Stmt], line: u32, col: u32) -> Result<(), ReshError> {
        self.begin_scope();
        for s in stmts {
            self.compile_stmt(s, false)?;
        }
        self.end_scope(line, col);
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt, keep_expr_val: bool) -> Result<(), ReshError> {
        let line = stmt.line;
        let col = stmt.col;
        match &stmt.kind {
            StmtKind::VarDecl { scope, name, init } => {
                self.compile_expr(init)?;
                match scope {
                    VarScope::Public => {
                        let c = self.add_str_const(name)?;
                        self.emit_op(Op::DefPublic, line, col);
                        self.emit_u16(c);
                    }
                    VarScope::Local | VarScope::Const => {
                        if self.scope_depth == 0 && self.parent.is_none() {
                            // Top-level local/const still stored in module locals
                        }
                        let slot = self.declare_local(name.clone(), *scope == VarScope::Const)?;
                        self.emit_op(Op::SetLocal, line, col);
                        self.emit_u16(slot);
                        self.emit_op(Op::Pop, line, col);
                    }
                }
            }
            StmtKind::Define {
                name,
                is_stroke,
                params,
                body,
            } => {
                let registered_name = if *is_stroke {
                    format!("+{name}")
                } else {
                    name.clone()
                };
                self.compile_lambda_proto(&registered_name, *is_stroke, params, body, line, col)?;
                let name_c = self.add_str_const(&registered_name)?;
                self.emit_op(Op::DefDefine, line, col);
                self.emit_u16(name_c);
                self.emit_u8(u8::from(*is_stroke));
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.compile_expr(cond)?;
                let else_jmp = self.emit_jump(Op::JumpIfFalse, line, col);
                self.compile_block(then_branch, line, col)?;
                if else_branch.is_empty() {
                    self.patch_jump(else_jmp);
                } else {
                    let end_jmp = self.emit_jump(Op::Jump, line, col);
                    self.patch_jump(else_jmp);
                    self.compile_block(else_branch, line, col)?;
                    self.patch_jump(end_jmp);
                }
            }
            StmtKind::While { cond, body } => {
                let start_ip = self.code.len();
                self.loops.push(LoopCtx {
                    scope_depth: self.scope_depth,
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                });
                self.compile_expr(cond)?;
                let exit_jmp = self.emit_jump(Op::JumpIfFalse, line, col);
                self.compile_block(body, line, col)?;
                let loop_back = self.emit_jump(Op::Jump, line, col);
                self.patch_jump_to(loop_back, start_ip);
                self.patch_jump(exit_jmp);
                let lctx = self.loops.pop().unwrap();
                for bj in lctx.break_jumps {
                    self.patch_jump(bj);
                }
                for cj in lctx.continue_jumps {
                    self.patch_jump_to(cj, start_ip);
                }
            }
            StmtKind::ForC {
                init,
                cond,
                step,
                body,
            } => {
                self.begin_scope();
                if let Some(init_stmt) = init {
                    self.compile_stmt(init_stmt, false)?;
                }
                let cond_ip = self.code.len();
                let exit_jmp = if let Some(c) = cond {
                    self.compile_expr(c)?;
                    Some(self.emit_jump(Op::JumpIfFalse, line, col))
                } else {
                    None
                };
                self.loops.push(LoopCtx {
                    scope_depth: self.scope_depth,
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                });
                self.compile_block(body, line, col)?;
                let step_ip = self.code.len();
                if let Some(s) = step {
                    self.compile_expr(s)?;
                    self.emit_op(Op::Pop, line, col);
                }
                let back = self.emit_jump(Op::Jump, line, col);
                self.patch_jump_to(back, cond_ip);
                if let Some(ej) = exit_jmp {
                    self.patch_jump(ej);
                }
                let lctx = self.loops.pop().unwrap();
                for bj in lctx.break_jumps {
                    self.patch_jump(bj);
                }
                for cj in lctx.continue_jumps {
                    self.patch_jump_to(cj, step_ip);
                }
                self.end_scope(line, col);
            }
            StmtKind::ForIn {
                var_name,
                iter,
                body,
            } => {
                // Desugar into hidden list + index local variables
                self.begin_scope();
                self.compile_expr(iter)?;
                let list_slot = self.declare_local("__iter_list".to_owned(), true)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(list_slot);
                self.emit_op(Op::Pop, line, col);

                let idx_c = self.add_const(ConstVal::Int(0))?;
                self.emit_op(Op::Const, line, col);
                self.emit_u16(idx_c);
                let idx_slot = self.declare_local("__iter_idx".to_owned(), false)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(idx_slot);
                self.emit_op(Op::Pop, line, col);

                self.emit_op(Op::Null, line, col);
                let item_slot = self.declare_local(var_name.clone(), false)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(item_slot);
                self.emit_op(Op::Pop, line, col);

                let cond_ip = self.code.len();
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(idx_slot);
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(list_slot);
                let len_c = self.add_str_const("len")?;
                self.emit_op(Op::CallMethod, line, col);
                self.emit_u16(len_c);
                self.emit_u16(0);
                self.emit_op(Op::Lt, line, col);
                let exit_jmp = self.emit_jump(Op::JumpIfFalse, line, col);

                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(list_slot);
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(idx_slot);
                self.emit_op(Op::GetIndex, line, col);
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(item_slot);
                self.emit_op(Op::Pop, line, col);

                self.loops.push(LoopCtx {
                    scope_depth: self.scope_depth,
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                });
                self.compile_block(body, line, col)?;

                let step_ip = self.code.len();
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(idx_slot);
                let one_c = self.add_const(ConstVal::Int(1))?;
                self.emit_op(Op::Const, line, col);
                self.emit_u16(one_c);
                self.emit_op(Op::Add, line, col);
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(idx_slot);
                self.emit_op(Op::Pop, line, col);

                let back = self.emit_jump(Op::Jump, line, col);
                self.patch_jump_to(back, cond_ip);
                self.patch_jump(exit_jmp);

                let lctx = self.loops.pop().unwrap();
                for bj in lctx.break_jumps {
                    self.patch_jump(bj);
                }
                for cj in lctx.continue_jumps {
                    self.patch_jump_to(cj, step_ip);
                }
                self.end_scope(line, col);
            }
            StmtKind::Match { expr, arms } => {
                self.begin_scope();
                self.compile_expr(expr)?;
                let scrutinee = self.declare_local("__match".to_owned(), true)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(scrutinee);
                self.emit_op(Op::Pop, line, col);

                let mut end_jumps = Vec::new();
                for arm in arms {
                    let next_arm_jmp = self.compile_pattern_check(scrutinee, &arm.pattern, line, col)?;
                    self.compile_block(&arm.body, line, col)?;
                    end_jumps.push(self.emit_jump(Op::Jump, line, col));
                    if let Some(j) = next_arm_jmp {
                        self.patch_jump(j);
                    }
                }
                for ej in end_jumps {
                    self.patch_jump(ej);
                }
                self.end_scope(line, col);
            }
            StmtKind::TryCatch {
                try_body,
                err_name,
                catch_body,
            } => {
                let catch_jmp = self.emit_jump(Op::TryPush, line, col);
                self.compile_block(try_body, line, col)?;
                self.emit_op(Op::TryPop, line, col);
                let end_jmp = self.emit_jump(Op::Jump, line, col);

                self.patch_jump(catch_jmp);
                self.begin_scope();
                // VM pushes the caught error string onto the stack before jumping to catch
                let err_slot = self.declare_local(err_name.clone(), true)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(err_slot);
                self.emit_op(Op::Pop, line, col);
                for s in catch_body {
                    self.compile_stmt(s, false)?;
                }
                self.end_scope(line, col);
                self.patch_jump(end_jmp);
            }
            StmtKind::Return(expr) => {
                if let Some(e) = expr {
                    self.compile_expr(e)?;
                } else {
                    self.emit_op(Op::Null, line, col);
                }
                self.close_locals_down_to(0, line, col);
                self.emit_op(Op::Return, line, col);
            }
            StmtKind::Break => {
                let lctx = self
                    .loops
                    .last()
                    .ok_or_else(|| ReshError::at("'break' outside loop", line, col))?
                    .clone();
                self.close_locals_down_to(lctx.scope_depth, line, col);
                let jmp = self.emit_jump(Op::Jump, line, col);
                self.loops.last_mut().unwrap().break_jumps.push(jmp);
            }
            StmtKind::Continue => {
                let lctx = self
                    .loops
                    .last()
                    .ok_or_else(|| ReshError::at("'continue' outside loop", line, col))?
                    .clone();
                self.close_locals_down_to(lctx.scope_depth, line, col);
                let jmp = self.emit_jump(Op::Jump, line, col);
                self.loops.last_mut().unwrap().continue_jumps.push(jmp);
            }
            StmtKind::Block(stmts) => {
                self.compile_block(stmts, line, col)?;
            }
            StmtKind::Expr(expr) => {
                if let ExprKind::Ident(name) = &expr.kind
                    && self.resolve_local(name).is_none()
                    && self.resolve_upvalue(name).is_none()
                    && !keep_expr_val
                {
                    let c = self.add_str_const(name)?;
                    self.emit_op(Op::ExecIdent, line, col);
                    self.emit_u16(c);
                } else {
                    self.compile_expr(expr)?;
                    if !keep_expr_val {
                        self.emit_op(Op::Pop, line, col);
                    }
                }
            }
            StmtKind::ShellCmd(raw) => {
                let c = self.add_str_const(raw)?;
                self.emit_op(Op::ShellExec, line, col);
                self.emit_u16(c);
            }
        }
        Ok(())
    }

    fn compile_pattern_check(
        &mut self,
        scrutinee_slot: u16,
        pat: &Pattern,
        line: u32,
        col: u32,
    ) -> Result<Option<usize>, ReshError> {
        match pat {
            Pattern::Wildcard => Ok(None),
            Pattern::Literal(expr) => {
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(scrutinee_slot);
                self.compile_expr(expr)?;
                self.emit_op(Op::Eq, line, col);
                Ok(Some(self.emit_jump(Op::JumpIfFalse, line, col)))
            }
            Pattern::Or(items) => {
                let mut hit_jumps = Vec::new();
                for item in items {
                    if matches!(item, Pattern::Wildcard) {
                        for h in hit_jumps {
                            self.patch_jump(h);
                        }
                        return Ok(None);
                    }
                    let miss = self.compile_pattern_check(scrutinee_slot, item, line, col)?;
                    hit_jumps.push(self.emit_jump(Op::Jump, line, col));
                    if let Some(m) = miss {
                        self.patch_jump(m);
                    }
                }
                let overall_miss = self.emit_jump(Op::Jump, line, col);
                for h in hit_jumps {
                    self.patch_jump(h);
                }
                Ok(Some(overall_miss))
            }
        }
    }

    fn compile_lambda_proto(
        &mut self,
        name: &str,
        is_stroke: bool,
        params: &[Param],
        body: &[Stmt],
        line: u32,
        col: u32,
    ) -> Result<(), ReshError> {
        let has_rest = params.last().is_some_and(|p| p.is_rest);
        let arity = params.len() as u16;
        let min_arity = params
            .iter()
            .filter(|p| !p.is_rest && p.default.is_none())
            .count() as u16;

        let parent_box = std::mem::replace(
            self,
            Compiler::new(name, arity, min_arity, has_rest, is_stroke),
        );
        self.parent = Some(Box::new(parent_box));

        for p in params {
            self.declare_local(p.name.clone(), false)?;
        }
        // Compile default values for omitted optional parameters
        for (idx, p) in params.iter().enumerate() {
            if let Some(def) = &p.default {
                self.emit_op(Op::GetLocal, line, col);
                self.emit_u16(idx as u16);
                self.emit_op(Op::Null, line, col);
                self.emit_op(Op::Eq, line, col);
                let skip = self.emit_jump(Op::JumpIfFalse, line, col);
                self.compile_expr(def)?;
                self.emit_op(Op::SetLocal, line, col);
                self.emit_u16(idx as u16);
                self.emit_op(Op::Pop, line, col);
                self.patch_jump(skip);
            }
        }

        for s in body {
            self.compile_stmt(s, false)?;
        }
        self.close_locals_down_to(0, line, col);
        self.emit_op(Op::Null, line, col);
        self.emit_op(Op::Return, line, col);

        let parent = self.parent.take().unwrap();
        let child = std::mem::replace(self, *parent);
        let upvals = child.upvalues.clone();
        let proto = Rc::new(child.finish());
        let proto_c = self.add_const(ConstVal::Proto(proto))?;
        self.emit_op(Op::Closure, line, col);
        self.emit_u16(proto_c);
        for uv in upvals {
            self.emit_u8(u8::from(uv.is_local));
            self.emit_u16(uv.index);
        }
        Ok(())
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<(), ReshError> {
        let line = expr.line;
        let col = expr.col;
        match &expr.kind {
            ExprKind::Null => self.emit_op(Op::Null, line, col),
            ExprKind::Bool(true) => self.emit_op(Op::True, line, col),
            ExprKind::Bool(false) => self.emit_op(Op::False, line, col),
            ExprKind::Int(n) => {
                let c = self.add_const(ConstVal::Int(*n))?;
                self.emit_op(Op::Const, line, col);
                self.emit_u16(c);
            }
            ExprKind::Float(f) => {
                let c = self.add_const(ConstVal::Float(*f))?;
                self.emit_op(Op::Const, line, col);
                self.emit_u16(c);
            }
            ExprKind::String(s) => {
                let c = self.add_str_const(s)?;
                self.emit_op(Op::Const, line, col);
                self.emit_u16(c);
            }
            ExprKind::InterpString(nodes) => {
                for node in nodes {
                    match node {
                        InterpNode::Literal(s) => {
                            let c = self.add_str_const(s)?;
                            self.emit_op(Op::Const, line, col);
                            self.emit_u16(c);
                        }
                        InterpNode::Expr { expr: e, fmt } => {
                            self.compile_expr(e)?;
                            let fc = self.add_str_const(fmt.as_deref().unwrap_or(""))?;
                            self.emit_op(Op::Format, line, col);
                            self.emit_u16(fc);
                        }
                        InterpNode::CmdCapture(cmd) => {
                            let cc = self.add_str_const(cmd)?;
                            self.emit_op(Op::ShellCapture, line, col);
                            self.emit_u16(cc);
                        }
                    }
                }
                let count = u16::try_from(nodes.len())
                    .map_err(|_| ReshError::at("too many interpolation parts", line, col))?;
                self.emit_op(Op::StrJoin, line, col);
                self.emit_u16(count);
            }
            ExprKind::Ident(name) => {
                if let Some((slot, _)) = self.resolve_local(name) {
                    self.emit_op(Op::GetLocal, line, col);
                    self.emit_u16(slot);
                } else if let Some((uv, _)) = self.resolve_upvalue(name) {
                    self.emit_op(Op::GetUpval, line, col);
                    self.emit_u16(uv);
                } else {
                    let c = self.add_str_const(name)?;
                    self.emit_op(Op::GetGlobal, line, col);
                    self.emit_u16(c);
                }
            }
            ExprKind::DollarVar(name) => {
                if let Some((slot, _)) = self.resolve_local(name) {
                    self.emit_op(Op::GetLocal, line, col);
                    self.emit_u16(slot);
                } else if let Some((uv, _)) = self.resolve_upvalue(name) {
                    self.emit_op(Op::GetUpval, line, col);
                    self.emit_u16(uv);
                } else {
                    let c = self.add_str_const(name)?;
                    self.emit_op(Op::GetDollar, line, col);
                    self.emit_u16(c);
                }
            }
            ExprKind::List(items) => {
                for item in items {
                    self.compile_expr(item)?;
                }
                let count = u16::try_from(items.len())
                    .map_err(|_| ReshError::at("list literal too large", line, col))?;
                self.emit_op(Op::BuildList, line, col);
                self.emit_u16(count);
            }
            ExprKind::Map(entries) => {
                for (k, v) in entries {
                    let kc = self.add_str_const(k)?;
                    self.emit_op(Op::Const, line, col);
                    self.emit_u16(kc);
                    self.compile_expr(v)?;
                }
                let count = u16::try_from(entries.len())
                    .map_err(|_| ReshError::at("map literal too large", line, col))?;
                self.emit_op(Op::BuildMap, line, col);
                self.emit_u16(count);
            }
            ExprKind::Lambda { params, body } => {
                self.compile_lambda_proto("<lambda>", false, params, body, line, col)?;
            }
            ExprKind::Unary { op, expr: inner } => {
                self.compile_expr(inner)?;
                let code = match op {
                    UnaryOp::Neg => Op::Neg,
                    UnaryOp::Not => Op::Not,
                    UnaryOp::BitNot => Op::BitNot,
                };
                self.emit_op(code, line, col);
            }
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::And => {
                    self.compile_expr(left)?;
                    let jmp = self.emit_jump(Op::JumpIfFalsePeek, line, col);
                    self.emit_op(Op::Pop, line, col);
                    self.compile_expr(right)?;
                    self.patch_jump(jmp);
                }
                BinaryOp::Or => {
                    self.compile_expr(left)?;
                    let jmp = self.emit_jump(Op::JumpIfTruePeek, line, col);
                    self.emit_op(Op::Pop, line, col);
                    self.compile_expr(right)?;
                    self.patch_jump(jmp);
                }
                BinaryOp::NullCoalesce => {
                    self.compile_expr(left)?;
                    let jmp = self.emit_jump(Op::JumpIfNotNullPeek, line, col);
                    self.emit_op(Op::Pop, line, col);
                    self.compile_expr(right)?;
                    self.patch_jump(jmp);
                }
                _ => {
                    self.compile_expr(left)?;
                    self.compile_expr(right)?;
                    let code = match op {
                        BinaryOp::Add => Op::Add,
                        BinaryOp::Sub => Op::Sub,
                        BinaryOp::Mul => Op::Mul,
                        BinaryOp::Div => Op::Div,
                        BinaryOp::FloorDiv => Op::FloorDiv,
                        BinaryOp::Mod => Op::Mod,
                        BinaryOp::Pow => Op::Pow,
                        BinaryOp::Eq => Op::Eq,
                        BinaryOp::Ne => Op::Ne,
                        BinaryOp::Lt => Op::Lt,
                        BinaryOp::Le => Op::Le,
                        BinaryOp::Gt => Op::Gt,
                        BinaryOp::Ge => Op::Ge,
                        BinaryOp::RegexMatch => Op::RegexMatch,
                        BinaryOp::In => Op::In,
                        BinaryOp::BitAnd => Op::BitAnd,
                        BinaryOp::BitOr => Op::BitOr,
                        BinaryOp::BitXor => Op::BitXor,
                        BinaryOp::Shl => Op::Shl,
                        BinaryOp::Shr => Op::Shr,
                        BinaryOp::UShr => Op::UShr,
                        BinaryOp::And | BinaryOp::Or | BinaryOp::NullCoalesce => unreachable!(),
                    };
                    self.emit_op(code, line, col);
                }
            },
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.compile_expr(cond)?;
                let else_jmp = self.emit_jump(Op::JumpIfFalse, line, col);
                self.compile_expr(then_expr)?;
                let end_jmp = self.emit_jump(Op::Jump, line, col);
                self.patch_jump(else_jmp);
                self.compile_expr(else_expr)?;
                self.patch_jump(end_jmp);
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Prop { object, field } = &callee.kind {
                    self.compile_expr(object)?;
                    for a in args {
                        self.compile_expr(a)?;
                    }
                    let fc = self.add_str_const(field)?;
                    let argc = u16::try_from(args.len())
                        .map_err(|_| ReshError::at("too many method arguments", line, col))?;
                    self.emit_op(Op::CallMethod, line, col);
                    self.emit_u16(fc);
                    self.emit_u16(argc);
                } else {
                    self.compile_expr(callee)?;
                    for a in args {
                        self.compile_expr(a)?;
                    }
                    let argc = u16::try_from(args.len())
                        .map_err(|_| ReshError::at("too many call arguments", line, col))?;
                    self.emit_op(Op::Call, line, col);
                    self.emit_u16(argc);
                }
            }
            ExprKind::Prop { object, field } => {
                self.compile_expr(object)?;
                let fc = self.add_str_const(field)?;
                self.emit_op(Op::GetProp, line, col);
                self.emit_u16(fc);
            }
            ExprKind::Index { object, index } => {
                self.compile_expr(object)?;
                self.compile_expr(index)?;
                self.emit_op(Op::GetIndex, line, col);
            }
            ExprKind::Slice {
                object,
                start,
                end,
                inclusive,
            } => {
                self.compile_expr(object)?;
                let mut flags = 0u8;
                if let Some(s) = start {
                    flags |= 1;
                    self.compile_expr(s)?;
                }
                if let Some(e) = end {
                    flags |= 2;
                    self.compile_expr(e)?;
                }
                if *inclusive {
                    flags |= 4;
                }
                self.emit_op(Op::Slice, line, col);
                self.emit_u8(flags);
            }
            ExprKind::Assign { target, op, value } => {
                self.compile_assign(target, *op, value, line, col)?;
            }
            ExprKind::IncDec {
                target,
                increment,
                prefix,
            } => {
                self.compile_inc_dec(target, *increment, *prefix, line, col)?;
            }
        }
        Ok(())
    }

    fn emit_compound_binop(&mut self, op: AssignOp, line: u32, col: u32) {
        let code = match op {
            AssignOp::Assign => return,
            AssignOp::Add => Op::Add,
            AssignOp::Sub => Op::Sub,
            AssignOp::Mul => Op::Mul,
            AssignOp::Div => Op::Div,
            AssignOp::FloorDiv => Op::FloorDiv,
            AssignOp::Mod => Op::Mod,
            AssignOp::Pow => Op::Pow,
            AssignOp::BitAnd => Op::BitAnd,
            AssignOp::BitOr => Op::BitOr,
            AssignOp::BitXor => Op::BitXor,
            AssignOp::Shl => Op::Shl,
            AssignOp::Shr => Op::Shr,
            AssignOp::UShr => Op::UShr,
        };
        self.emit_op(code, line, col);
    }

    fn compile_assign(
        &mut self,
        target: &Expr,
        op: AssignOp,
        value: &Expr,
        line: u32,
        col: u32,
    ) -> Result<(), ReshError> {
        match &target.kind {
            ExprKind::Ident(name) | ExprKind::DollarVar(name) => {
                let is_dollar = matches!(target.kind, ExprKind::DollarVar(_));
                if let Some((slot, is_const)) = self.resolve_local(name) {
                    if is_const {
                        return Err(ReshError::at("cannot reassign const variable", line, col));
                    }
                    if op != AssignOp::Assign {
                        self.emit_op(Op::GetLocal, line, col);
                        self.emit_u16(slot);
                        self.compile_expr(value)?;
                        self.emit_compound_binop(op, line, col);
                    } else {
                        self.compile_expr(value)?;
                    }
                    self.emit_op(Op::SetLocal, line, col);
                    self.emit_u16(slot);
                } else if let Some((uv, is_const)) = self.resolve_upvalue(name) {
                    if is_const {
                        return Err(ReshError::at("cannot reassign const variable", line, col));
                    }
                    if op != AssignOp::Assign {
                        self.emit_op(Op::GetUpval, line, col);
                        self.emit_u16(uv);
                        self.compile_expr(value)?;
                        self.emit_compound_binop(op, line, col);
                    } else {
                        self.compile_expr(value)?;
                    }
                    self.emit_op(Op::SetUpval, line, col);
                    self.emit_u16(uv);
                } else {
                    let c = self.add_str_const(name)?;
                    let get_op = if is_dollar { Op::GetDollar } else { Op::GetGlobal };
                    let set_op = if is_dollar { Op::SetDollar } else { Op::SetGlobal };
                    if op != AssignOp::Assign {
                        self.emit_op(get_op, line, col);
                        self.emit_u16(c);
                        self.compile_expr(value)?;
                        self.emit_compound_binop(op, line, col);
                    } else {
                        self.compile_expr(value)?;
                    }
                    self.emit_op(set_op, line, col);
                    self.emit_u16(c);
                }
            }
            ExprKind::Prop { object, field } => {
                let fc = self.add_str_const(field)?;
                self.compile_expr(object)?;
                if op != AssignOp::Assign {
                    self.emit_op(Op::Dup, line, col);
                    self.emit_op(Op::GetProp, line, col);
                    self.emit_u16(fc);
                    self.compile_expr(value)?;
                    self.emit_compound_binop(op, line, col);
                } else {
                    self.compile_expr(value)?;
                }
                self.emit_op(Op::SetProp, line, col);
                self.emit_u16(fc);
            }
            ExprKind::Index { object, index } => {
                self.compile_expr(object)?;
                self.compile_expr(index)?;
                if op != AssignOp::Assign {
                    self.compile_expr(object)?;
                    self.compile_expr(index)?;
                    self.emit_op(Op::GetIndex, line, col);
                    self.compile_expr(value)?;
                    self.emit_compound_binop(op, line, col);
                } else {
                    self.compile_expr(value)?;
                }
                self.emit_op(Op::SetIndex, line, col);
            }
            _ => return Err(ReshError::at("invalid assignment target", line, col)),
        }
        Ok(())
    }

    fn compile_inc_dec(
        &mut self,
        target: &Expr,
        increment: bool,
        prefix: bool,
        line: u32,
        col: u32,
    ) -> Result<(), ReshError> {
        let delta_op = if increment { Op::Add } else { Op::Sub };
        let one_c = self.add_const(ConstVal::Int(1))?;
        match &target.kind {
            ExprKind::Ident(name) | ExprKind::DollarVar(name) => {
                let is_dollar = matches!(target.kind, ExprKind::DollarVar(_));
                if let Some((slot, is_const)) = self.resolve_local(name) {
                    if is_const {
                        return Err(ReshError::at("cannot mutate const variable", line, col));
                    }
                    self.emit_op(Op::GetLocal, line, col);
                    self.emit_u16(slot);
                    if !prefix {
                        self.emit_op(Op::Dup, line, col);
                    }
                    self.emit_op(Op::Const, line, col);
                    self.emit_u16(one_c);
                    self.emit_op(delta_op, line, col);
                    self.emit_op(Op::SetLocal, line, col);
                    self.emit_u16(slot);
                    if !prefix {
                        self.emit_op(Op::Pop, line, col);
                    }
                } else if let Some((uv, is_const)) = self.resolve_upvalue(name) {
                    if is_const {
                        return Err(ReshError::at("cannot mutate const variable", line, col));
                    }
                    self.emit_op(Op::GetUpval, line, col);
                    self.emit_u16(uv);
                    if !prefix {
                        self.emit_op(Op::Dup, line, col);
                    }
                    self.emit_op(Op::Const, line, col);
                    self.emit_u16(one_c);
                    self.emit_op(delta_op, line, col);
                    self.emit_op(Op::SetUpval, line, col);
                    self.emit_u16(uv);
                    if !prefix {
                        self.emit_op(Op::Pop, line, col);
                    }
                } else {
                    let c = self.add_str_const(name)?;
                    let get_op = if is_dollar { Op::GetDollar } else { Op::GetGlobal };
                    let set_op = if is_dollar { Op::SetDollar } else { Op::SetGlobal };
                    self.emit_op(get_op, line, col);
                    self.emit_u16(c);
                    if !prefix {
                        self.emit_op(Op::Dup, line, col);
                    }
                    self.emit_op(Op::Const, line, col);
                    self.emit_u16(one_c);
                    self.emit_op(delta_op, line, col);
                    self.emit_op(set_op, line, col);
                    self.emit_u16(c);
                    if !prefix {
                        self.emit_op(Op::Pop, line, col);
                    }
                }
            }
            _ => return Err(ReshError::at("invalid increment/decrement target", line, col)),
        }
        Ok(())
    }
}

// --- Binary RSHB serialization & deserialization ---

pub fn is_rshb_bytecode(bytes: &[u8]) -> bool {
    bytes.starts_with(&RSHB_MAGIC)
}

pub fn encode_rshb(proto: &FunctionProto, source_hash: [u8; 32]) -> Vec<u8> {
    let mut payload = Vec::new();
    write_proto(&mut payload, proto);
    let checksum = crc32(&payload);

    let mut out = Vec::with_capacity(4 + 4 + 4 + 32 + 4 + payload.len());
    out.extend_from_slice(&RSHB_MAGIC);
    out.extend_from_slice(&RSHB_ABI_VERSION.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&source_hash);
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&payload);
    out
}

pub fn decode_rshb(bytes: &[u8]) -> Result<(Rc<FunctionProto>, [u8; 32]), ReshError> {
    const HEADER_LEN: usize = 4 + 4 + 4 + 32 + 4;
    if bytes.len() < HEADER_LEN || &bytes[..4] != &RSHB_MAGIC {
        return Err(ReshError::new("invalid RSHB bytecode header"));
    }
    let abi = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if abi != RSHB_ABI_VERSION {
        return Err(ReshError::new(format!(
            "RSHB ABI version mismatch (got {abi}, expected {RSHB_ABI_VERSION})"
        )));
    }
    let mut source_hash = [0u8; 32];
    source_hash.copy_from_slice(&bytes[12..44]);
    let expected_crc = u32::from_le_bytes(bytes[44..48].try_into().unwrap());
    let payload = &bytes[HEADER_LEN..];
    if crc32(payload) != expected_crc {
        return Err(ReshError::new("RSHB bytecode checksum mismatch"));
    }
    let mut cur = 0usize;
    let proto = read_proto(payload, &mut cur)?;
    Ok((Rc::new(proto), source_hash))
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}

fn write_proto(out: &mut Vec<u8>, p: &FunctionProto) {
    write_str(out, &p.name);
    out.extend_from_slice(&p.arity.to_le_bytes());
    out.extend_from_slice(&p.min_arity.to_le_bytes());
    out.push(u8::from(p.has_rest));
    out.push(u8::from(p.is_stroke));
    out.extend_from_slice(&p.local_count.to_le_bytes());
    out.extend_from_slice(&(p.slot_names.len() as u32).to_le_bytes());
    for s in &p.slot_names {
        write_str(out, s);
    }
    out.extend_from_slice(&(p.upvalues.len() as u32).to_le_bytes());
    for u in &p.upvalues {
        out.push(u8::from(u.is_local));
        out.extend_from_slice(&u.index.to_le_bytes());
    }
    out.extend_from_slice(&(p.constants.len() as u32).to_le_bytes());
    for c in &p.constants {
        match c {
            ConstVal::Null => out.push(0),
            ConstVal::Bool(b) => {
                out.push(1);
                out.push(u8::from(*b));
            }
            ConstVal::Int(n) => {
                out.push(2);
                out.extend_from_slice(&n.to_le_bytes());
            }
            ConstVal::Float(f) => {
                out.push(3);
                out.extend_from_slice(&f.to_le_bytes());
            }
            ConstVal::Str(s) => {
                out.push(4);
                write_str(out, s);
            }
            ConstVal::Proto(sub) => {
                out.push(5);
                write_proto(out, sub);
            }
        }
    }
    out.extend_from_slice(&(p.code.len() as u32).to_le_bytes());
    out.extend_from_slice(&p.code);
    out.extend_from_slice(&(p.debug_locs.len() as u32).to_le_bytes());
    for &(ip, line, col) in &p.debug_locs {
        out.extend_from_slice(&ip.to_le_bytes());
        out.extend_from_slice(&line.to_le_bytes());
        out.extend_from_slice(&col.to_le_bytes());
    }
}

fn read_bytes<'a>(buf: &'a [u8], cur: &mut usize, n: usize) -> Result<&'a [u8], ReshError> {
    if *cur + n > buf.len() {
        return Err(ReshError::new("truncated RSHB bytecode"));
    }
    let slice = &buf[*cur..*cur + n];
    *cur += n;
    Ok(slice)
}

fn read_u8(buf: &[u8], cur: &mut usize) -> Result<u8, ReshError> {
    Ok(read_bytes(buf, cur, 1)?[0])
}

fn read_u16(buf: &[u8], cur: &mut usize) -> Result<u16, ReshError> {
    Ok(u16::from_le_bytes(read_bytes(buf, cur, 2)?.try_into().unwrap()))
}

fn read_u32(buf: &[u8], cur: &mut usize) -> Result<u32, ReshError> {
    Ok(u32::from_le_bytes(read_bytes(buf, cur, 4)?.try_into().unwrap()))
}

fn read_str(buf: &[u8], cur: &mut usize) -> Result<String, ReshError> {
    let len = read_u32(buf, cur)? as usize;
    let bytes = read_bytes(buf, cur, len)?;
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| ReshError::new("invalid UTF-8 string in RSHB"))
}

fn read_proto(buf: &[u8], cur: &mut usize) -> Result<FunctionProto, ReshError> {
    let name = read_str(buf, cur)?;
    let arity = read_u16(buf, cur)?;
    let min_arity = read_u16(buf, cur)?;
    let has_rest = read_u8(buf, cur)? != 0;
    let is_stroke = read_u8(buf, cur)? != 0;
    let local_count = read_u16(buf, cur)?;
    let sn_len = read_u32(buf, cur)? as usize;
    let mut slot_names = Vec::with_capacity(sn_len.min(1024));
    for _ in 0..sn_len {
        slot_names.push(read_str(buf, cur)?);
    }
    let uv_len = read_u32(buf, cur)? as usize;
    let mut upvalues = Vec::with_capacity(uv_len.min(1024));
    for _ in 0..uv_len {
        let is_local = read_u8(buf, cur)? != 0;
        let index = read_u16(buf, cur)?;
        upvalues.push(UpvalueDesc { is_local, index });
    }
    let const_len = read_u32(buf, cur)? as usize;
    let mut constants = Vec::with_capacity(const_len.min(4096));
    for _ in 0..const_len {
        let tag = read_u8(buf, cur)?;
        let val = match tag {
            0 => ConstVal::Null,
            1 => ConstVal::Bool(read_u8(buf, cur)? != 0),
            2 => ConstVal::Int(i64::from_le_bytes(read_bytes(buf, cur, 8)?.try_into().unwrap())),
            3 => ConstVal::Float(f64::from_le_bytes(
                read_bytes(buf, cur, 8)?.try_into().unwrap(),
            )),
            4 => ConstVal::Str(read_str(buf, cur)?),
            5 => ConstVal::Proto(Rc::new(read_proto(buf, cur)?)),
            _ => return Err(ReshError::new("invalid RSHB constant tag")),
        };
        constants.push(val);
    }
    let code_len = read_u32(buf, cur)? as usize;
    let code = read_bytes(buf, cur, code_len)?.to_vec();
    let loc_len = read_u32(buf, cur)? as usize;
    let mut debug_locs = Vec::with_capacity(loc_len.min(4096));
    for _ in 0..loc_len {
        let ip = read_u32(buf, cur)?;
        let line = read_u32(buf, cur)?;
        let col = read_u32(buf, cur)?;
        debug_locs.push((ip, line, col));
    }
    Ok(FunctionProto {
        name,
        arity,
        min_arity,
        has_rest,
        is_stroke,
        local_count,
        slot_names,
        upvalues,
        constants,
        code,
        debug_locs,
    })
}

/// Pure-Rust SHA-256 for source hashing and cache validation.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hex_hash(hash: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in hash {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Simple bounded in-memory LRU cache of compiled prototypes keyed by SHA-256 hash.
pub struct BytecodeLruCache {
    cap: usize,
    entries: HashMap<[u8; 32], Rc<FunctionProto>>,
    order: VecDeque<[u8; 32]>,
}

impl BytecodeLruCache {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn get(&mut self, hash: &[u8; 32]) -> Option<Rc<FunctionProto>> {
        let proto = self.entries.get(hash)?.clone();
        self.order.retain(|k| k != hash);
        self.order.push_back(*hash);
        Some(proto)
    }

    pub fn insert(&mut self, hash: [u8; 32], proto: Rc<FunctionProto>) {
        if self.entries.contains_key(&hash) {
            self.order.retain(|k| k != &hash);
        } else if self.entries.len() >= self.cap
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(hash, proto);
        self.order.push_back(hash);
    }
}
