//! The interpreter: statements, expressions, and the runner's control signals.
//!
//! The runner's statement handlers return 0 to continue, and −2 exit, −3 break,
//! −4 continue or −1 error to propagate. Those are `Signal` here; errors travel
//! as `Err` because they have text and a position.

use crate::ast::{BinOp, Expr, Scope, Stmt, UnOp};
use crate::error::Error;
use crate::host::{Host, Who};
use crate::scope::Scope as Vars;
use crate::value::Value;

#[derive(Debug, PartialEq)]
pub enum Signal {
    Normal,
    Exit,
    Break,
    Continue,
    Return(Value),
}

pub struct Interp<'h> {
    pub vars: Vars,
    pub host: &'h mut dyn Host,
    /// Nesting limit for script recursion; the runner's stack is finite too.
    pub depth: usize,
    /// Scripts by name. The runner resolves a name against the script table
    /// before the builtin table, so a script wins over a builtin of that name.
    pub scripts: std::rc::Rc<std::collections::HashMap<String, std::rc::Rc<Vec<Stmt>>>>,
}

/// The runner's argument registers.
pub const ARGUMENT_SLOTS: usize = 16;
/// How deep scripts may nest before the VM gives up, like a stack overflow.
pub const MAX_DEPTH: usize = 4096;

impl<'h> Interp<'h> {
    pub fn new(host: &'h mut dyn Host) -> Self {
        Interp {
            vars: Vars::new(),
            host,
            depth: 0,
            scripts: std::rc::Rc::new(std::collections::HashMap::new()),
        }
    }

    /// Run a program. `exit` ends it; `return` yields its value.
    pub fn run(&mut self, program: &[Stmt]) -> Result<Value, Error> {
        for s in program {
            match self.exec(s)? {
                Signal::Normal => {}
                Signal::Exit => break,
                Signal::Return(v) => return Ok(v),
                Signal::Break | Signal::Continue => {
                    return Err(Error::Message("break/continue outside a loop"))
                }
            }
        }
        Ok(Value::Real(0.0))
    }

    fn exec_block(&mut self, body: &[Stmt]) -> Result<Signal, Error> {
        self.vars.push_block();
        let mut out = Signal::Normal;
        for s in body {
            match self.exec(s) {
                Ok(Signal::Normal) => {}
                Ok(sig) => {
                    out = sig;
                    break;
                }
                Err(e) => {
                    self.vars.pop_block();
                    return Err(e);
                }
            }
        }
        self.vars.pop_block();
        Ok(out)
    }

    fn truth(&mut self, e: &Expr) -> Result<bool, Error> {
        let v = self.eval(e)?;
        match v {
            Value::Real(n) => Ok(n >= 0.5),
            Value::Str(_) => Err(Error::ExpressionExpected),
        }
    }

    fn exec(&mut self, s: &Stmt) -> Result<Signal, Error> {
        match s {
            Stmt::Block(body) => self.exec_block(body),
            Stmt::If { cond, then, els } => {
                if self.truth(cond)? {
                    self.exec(then)
                } else if let Some(e) = els {
                    self.exec(e)
                } else {
                    Ok(Signal::Normal)
                }
            }
            Stmt::While { cond, body } => {
                while self.truth(cond)? {
                    match self.exec(body)? {
                        Signal::Normal | Signal::Continue => {}
                        Signal::Break => break,
                        other => return Ok(other),
                    }
                }
                Ok(Signal::Normal)
            }
            Stmt::DoUntil { body, cond } => {
                loop {
                    match self.exec(body)? {
                        Signal::Normal | Signal::Continue => {}
                        Signal::Break => break,
                        other => return Ok(other),
                    }
                    if self.truth(cond)? {
                        break;
                    }
                }
                Ok(Signal::Normal)
            }
            Stmt::For { init, cond, step, body } => {
                self.vars.push_block();
                let result = (|| {
                    if let Some(i) = init {
                        self.exec(i)?;
                    }
                    loop {
                        if let Some(c) = cond {
                            if !self.truth(c)? {
                                break;
                            }
                        }
                        match self.exec(body)? {
                            Signal::Normal | Signal::Continue => {}
                            Signal::Break => break,
                            other => return Ok(other),
                        }
                        if let Some(st) = step {
                            self.exec(st)?;
                        }
                    }
                    Ok(Signal::Normal)
                })();
                self.vars.pop_block();
                result
            }
            Stmt::Repeat { count, body } => {
                let n = self.eval(count)?;
                let n = match n {
                    Value::Real(v) => v,
                    Value::Str(_) => return Err(Error::ExpressionExpected),
                };
                let mut i = 0i64;
                while (i as f64) < n {
                    match self.exec(body)? {
                        Signal::Normal | Signal::Continue => {}
                        Signal::Break => break,
                        other => return Ok(other),
                    }
                    i += 1;
                }
                Ok(Signal::Normal)
            }
            Stmt::Switch { value, cases } => {
                let subject = self.eval(value)?;
                let mut matched = None;
                let mut default = None;
                for (i, (label, _)) in cases.iter().enumerate() {
                    match label {
                        Some(e) => {
                            let v = self.eval(e)?;
                            let same = match (&subject, &v) {
                                (Value::Real(a), Value::Real(b)) => a == b,
                                (Value::Str(a), Value::Str(b)) => a == b,
                                _ => false,
                            };
                            if same {
                                matched = Some(i);
                                break;
                            }
                        }
                        None => default = Some(i),
                    }
                }
                let start = matched.or(default);
                if let Some(start) = start {
                    // Fall through case bodies until a break.
                    for (_, body) in &cases[start..] {
                        match self.exec_block(body)? {
                            Signal::Normal => {}
                            Signal::Break => return Ok(Signal::Normal),
                            other => return Ok(other),
                        }
                    }
                }
                Ok(Signal::Normal)
            }
            Stmt::With { target, body } => {
                let t = self.eval(target)?;
                let ids = self.host.select(&t)?;
                for id in ids {
                    self.host.enter_instance(id);
                    let r = self.exec(body);
                    self.host.leave_instance();
                    match r? {
                        Signal::Normal | Signal::Continue => {}
                        Signal::Break => break,
                        other => return Ok(other),
                    }
                }
                Ok(Signal::Normal)
            }
            Stmt::Var(names) => {
                self.vars.declare_local(names);
                Ok(Signal::Normal)
            }
            Stmt::GlobalVar(names) => {
                self.vars.declare_global(names);
                Ok(Signal::Normal)
            }
            Stmt::Assign { target, op, value } => {
                let v = self.eval(value)?;
                let (name, scope, idx_exprs) = match target {
                    Expr::Var { name, scope, index } => (name, scope, index),
                    Expr::ObjectVar { object, field, index } => {
                        // Object.field = value writes that object's instance.
                        // Compound operators read the current value through the
                        // same qualified path first — `Monkey.fakehp += 1` is
                        // `Monkey.fakehp = Monkey.fakehp + 1`; writing the bare
                        // RHS loses the accumulation (the stuck fakehp bug).
                        let mut vals = Vec::with_capacity(index.len());
                        for e in index {
                            vals.push(self.eval(e)?);
                        }
                        let idx = Vars::encode_index(&vals)?;
                        let final_value = match op {
                            None => v,
                            Some(bin) => {
                                let cur = self.host.object_get(object, field, idx)?;
                                apply(*bin, &cur, &v)?
                            }
                        };
                        self.host.object_set(object, field, idx, final_value)?;
                        return Ok(Signal::Normal);
                    }
                    other => return Err(Error::Message(leak(format!("cannot assign to {other:?}")))),
                };
                let idx = if idx_exprs.is_empty() {
                    None
                } else {
                    let mut vals = Vec::with_capacity(idx_exprs.len());
                    for e in idx_exprs {
                        vals.push(self.eval(e)?);
                    }
                    Vars::encode_index(&vals)?
                };
                let who = match scope {
                    crate::ast::Scope::Other => Who::Other,
                    crate::ast::Scope::Global => Who::Global,
                    _ => Who::Self_,
                };
                let final_value = match op {
                    None => v,
                    Some(bin) => {
                        let cur = self.vars.get(name, idx, who, self.host)?;
                        apply(*bin, &cur, &v)?
                    }
                };
                self.vars.set(name, idx, who, self.host, final_value)?;
                Ok(Signal::Normal)
            }
            Stmt::Expr(e) => {
                self.eval(e)?;
                Ok(Signal::Normal)
            }
            Stmt::Exit => Ok(Signal::Exit),
            Stmt::Return(v) => {
                let v = match v {
                    Some(e) => self.eval(e)?,
                    None => Value::Real(0.0),
                };
                Ok(Signal::Return(v))
            }
            Stmt::Break => Ok(Signal::Break),
            Stmt::Continue => Ok(Signal::Continue),
        }
    }

    pub fn eval(&mut self, e: &Expr) -> Result<Value, Error> {
        match e {
            Expr::Num(n) => Ok(Value::Real(*n)),
            Expr::Str(s) => Ok(Value::Str(s.as_str().into())),
            Expr::Var { name, scope, index } => {
                let idx = if index.is_empty() {
                    None
                } else {
                    let mut vals = Vec::with_capacity(index.len());
                    for i in index {
                        vals.push(self.eval(i)?);
                    }
                    Vars::encode_index(&vals)?
                };
                let who = match scope {
                    Scope::Other => Who::Other,
                    Scope::Global => Who::Global,
                    _ => Who::Self_,
                };
                self.vars.get(name, idx, who, self.host)
            }
            Expr::Unary { op, rhs } => {
                let v = self.eval(rhs)?;
                match (op, v) {
                    (UnOp::Not, Value::Real(n)) => Ok(Value::Real(if n >= 0.5 { 0.0 } else { 1.0 })),
                    (UnOp::Neg, Value::Real(n)) => Ok(Value::Real(-n)),
                    (UnOp::Plus, v @ Value::Real(_)) => Ok(v),
                    (UnOp::BNot, Value::Real(n)) => Ok(Value::Real(!(n as i64) as f64)),
                    _ => Err(Error::Type),
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let a = self.eval(lhs)?;
                let b = self.eval(rhs)?;
                apply(*op, &a, &b)
            }
            Expr::ObjectVar { object, field, index } => {
                let idx = if index.is_empty() {
                    None
                } else {
                    let mut vals = Vec::with_capacity(index.len());
                    for i in index {
                        vals.push(self.eval(i)?);
                    }
                    Vars::encode_index(&vals)?
                };
                self.host.object_get(object, field, idx)
            }
            Expr::Call { name, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?);
                }
                // Scripts resolve before builtins, as FUN_005294cc does.
                if let Some(body) = self.scripts.get(name).cloned() {
                    return self.call_script(name, &body, &vals);
                }
                // Enforce the runner's arity/Pro contract for names in its
                // builtin table. Names outside it (the runtime's DnD action
                // handlers) still resolve through the host without a table
                // verdict, so this cannot reject an action the game uses.
                if crate::registry::lookup(name).is_some() {
                    crate::registry::check_call(name, vals.len(), false)?;
                }
                self.host.call(name, &vals)
            }
        }
    }
}

impl<'h> Interp<'h> {
    pub fn add_script(&mut self, name: impl Into<String>, body: Vec<Stmt>) {
        std::rc::Rc::make_mut(&mut self.scripts).insert(name.into(), std::rc::Rc::new(body));
    }

    /// Call a script: bind `argument0..15` (missing ones read 0, as the runner
    /// zeroes the rest of its buffer), run the body, take its return value.
    pub fn call_script(&mut self, name: &str, body: &[Stmt], args: &[Value]) -> Result<Value, Error> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::Message("script recursion too deep"));
        }
        let mut frame = std::collections::BTreeMap::new();
        for i in 0..ARGUMENT_SLOTS {
            frame.insert(
                format!("argument{i}"),
                args.get(i).cloned().unwrap_or(Value::Real(0.0)),
            );
        }
        // The runner's 384-byte argument buffer also backs argument_count.
        frame.insert("argument_count".into(), Value::Real(args.len() as f64));
        self.depth += 1;
        self.vars.push_frame(frame);
        let result = self.exec_block(body);
        self.vars.pop_block();
        self.depth -= 1;
        match result {
            Ok(Signal::Return(v)) => Ok(v),
            Ok(Signal::Normal) | Ok(Signal::Exit) => Ok(Value::Real(0.0)),
            Ok(Signal::Break) | Ok(Signal::Continue) => Err(Error::Message(
                leak(format!("break or continue escaped script {name}")),
            )),
            Err(e) => Err(e),
        }
    }
}

fn apply(op: BinOp, a: &Value, b: &Value) -> Result<Value, Error> {
    match op {
        BinOp::Add => a.add(b),
        BinOp::Sub => a.sub(b),
        BinOp::Mul => a.mul(b),
        BinOp::Div => a.div_real(b),
        BinOp::IntDiv => a.div(b),
        BinOp::Mod => a.modulo(b),
        BinOp::And => a.and_(b),
        BinOp::Or => a.or_(b),
        BinOp::Xor => a.xor(b),
        BinOp::BXor => a.bxor(b),
        BinOp::BAnd => a.band(b),
        BinOp::BOr => a.bor(b),
        BinOp::Shl => a.shl(b),
        BinOp::Shr => a.shr(b),
        BinOp::Lt => a.less(b),
        BinOp::Le => a.less_eq(b),
        BinOp::Gt => a.greater(b),
        BinOp::Ge => a.greater_eq(b),
        BinOp::Eq => a.equal(b),
        BinOp::Ne => a.not_equal(b),
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}
