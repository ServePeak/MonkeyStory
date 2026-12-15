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
enum Signal {
    Normal,
    Exit,
    Break,
    Continue,
    Return(Value),
}

/// The interpreter state: the host, the scope stack and the script table.
pub struct Interp<'h> {
    pub vars: Vars,
    pub host: &'h mut dyn Host,
    /// Recycled argument/index buffers for `Expr::Call` and index
    /// evaluation. A stack (not a single slot) because evaluating one
    /// call's arguments can itself evaluate nested calls; each nested
    /// eval pops its own buffer and returns it before the outer fills
    /// further. Host calls get a fresh `Interp`, so a buffer can never
    /// be borrowed across a host dispatch.
    args_scratch: Vec<Vec<Value>>,
    /// Nesting limit for script recursion; the runner's stack is finite too.
    pub depth: usize,
    /// Scripts by name. The runner resolves a name against the script table
    /// before the builtin table, so a script wins over a builtin of that name.
    pub scripts: std::rc::Rc<std::collections::HashMap<String, std::rc::Rc<Vec<Stmt>>>>,
    /// Index of the top-level statement currently executing (or the one
    /// that aborted with `DialogPending`). The world layer reads it to
    /// resume a suspended dialog statement.
    pub current_stmt: usize,
}

thread_local! {
    /// The shared empty script table. `Interp::new` used to allocate a fresh
    /// empty `HashMap` (and its `Rc`) on every construction — every
    /// `eval_expression` — only for the world layer to overwrite it with the
    /// game's real table. Tests that call `add_script` copy-on-write via
    /// `Rc::make_mut`, so sharing the empty table is safe.
    static EMPTY_SCRIPTS: std::rc::Rc<std::collections::HashMap<String, std::rc::Rc<Vec<Stmt>>>> =
        std::rc::Rc::new(std::collections::HashMap::new());
}

fn empty_scripts() -> std::rc::Rc<std::collections::HashMap<String, std::rc::Rc<Vec<Stmt>>>> {
    EMPTY_SCRIPTS.with(std::rc::Rc::clone)
}

/// The runner's argument registers.
const ARGUMENT_SLOTS: usize = 16;
/// How deep scripts may nest before the VM gives up, like a stack overflow.
const MAX_DEPTH: usize = 4096;

impl<'h> Interp<'h> {
    /// A fresh interpreter over `host` (borrowed for the interpreter's life).
    pub fn new(host: &'h mut dyn Host) -> Self {
        Interp {
            vars: Vars::new(),
            host,
            args_scratch: Vec::new(),
            depth: 0,
            scripts: empty_scripts(),
            current_stmt: 0,
        }
    }

    /// Run a program. `exit` ends it; `return` yields its value.
    pub fn run(&mut self, program: &[Stmt]) -> Result<Value, Error> {
        self.run_from(program, 0)
    }

    /// Run statements from `from` to the end of `program`.
    pub fn run_from(&mut self, program: &[Stmt], from: usize) -> Result<Value, Error> {
        for (idx, s) in program.iter().enumerate().skip(from) {
            self.current_stmt = idx;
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

    /// Take a recycled buffer for evaluating `exprs` into call arguments
    /// or an index list; `put_vals` returns it emptied. On error paths the
    /// buffer is simply dropped — correctness over recycling.
    fn take_vals(&mut self) -> Vec<Value> {
        let mut v = self.args_scratch.pop().unwrap_or_default();
        v.clear();
        v
    }

    fn put_vals(&mut self, v: Vec<Value>) {
        self.args_scratch.push(v);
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
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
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
                    Expr::ObjectVar {
                        object,
                        field,
                        index,
                    } => {
                        // Object.field = value writes that object's instance.
                        // Compound operators read the current value through the
                        // same qualified path first — `Monkey.fakehp += 1` is
                        // `Monkey.fakehp = Monkey.fakehp + 1`; writing the bare
                        // RHS loses the accumulation (the stuck fakehp bug).
                        let mut vals = self.take_vals();
                        for e in index {
                            vals.push(self.eval(e)?);
                        }
                        let idx = Vars::encode_index(&vals)?;
                        self.put_vals(vals);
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
                    other => {
                        return Err(Error::Message(leak(format!("cannot assign to {other:?}"))))
                    }
                };
                let idx = if idx_exprs.is_empty() {
                    None
                } else {
                    let mut vals = self.take_vals();
                    for e in idx_exprs {
                        vals.push(self.eval(e)?);
                    }
                    let idx = Vars::encode_index(&vals)?;
                    self.put_vals(vals);
                    idx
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

    /// Evaluate one expression in the current scope.
    pub fn eval(&mut self, e: &Expr) -> Result<Value, Error> {
        match e {
            Expr::Num(n) => Ok(Value::Real(*n)),
            Expr::Str(s) => Ok(Value::Str(std::rc::Rc::clone(s))),
            Expr::Var { name, scope, index } => {
                let idx = if index.is_empty() {
                    None
                } else {
                    let mut vals = self.take_vals();
                    for i in index {
                        vals.push(self.eval(i)?);
                    }
                    let idx = Vars::encode_index(&vals)?;
                    self.put_vals(vals);
                    idx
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
                    (UnOp::Not, Value::Real(n)) => {
                        Ok(Value::Real(if n >= 0.5 { 0.0 } else { 1.0 }))
                    }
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
            Expr::ObjectVar {
                object,
                field,
                index,
            } => {
                let idx = if index.is_empty() {
                    None
                } else {
                    let mut vals = self.take_vals();
                    for i in index {
                        vals.push(self.eval(i)?);
                    }
                    let idx = Vars::encode_index(&vals)?;
                    self.put_vals(vals);
                    idx
                };
                self.host.object_get(object, field, idx)
            }
            Expr::Call { name, args } => {
                let mut vals = self.take_vals();
                for a in args {
                    vals.push(self.eval(a)?);
                }
                // Scripts resolve before builtins, as FUN_005294cc does.
                if let Some(body) = self.scripts.get(name).cloned() {
                    let r = self.call_script(name, &body, &vals);
                    self.put_vals(vals);
                    return r;
                }
                // Enforce the runner's arity/Pro contract for names in its
                // builtin table. Names outside it (the runtime's DnD action
                // handlers) still resolve through the host without a table
                // verdict, so this cannot reject an action the game uses.
                if crate::registry::lookup(name).is_some() {
                    let r = crate::registry::check_call(name, vals.len(), false)
                        .and_then(|()| self.host.call(name, &vals));
                    self.put_vals(vals);
                    return r;
                }
                let r = self.host.call(name, &vals);
                self.put_vals(vals);
                r
            }
        }
    }
}

impl<'h> Interp<'h> {
    /// Register a script body under a name; returns its slot.
    pub fn add_script(&mut self, name: impl Into<String>, body: Vec<Stmt>) {
        std::rc::Rc::make_mut(&mut self.scripts).insert(name.into(), std::rc::Rc::new(body));
    }

    /// Call a script: bind `argument0..15` (missing ones read 0, as the runner
    /// zeroes the rest of its buffer), run the body, take its return value.
    pub fn call_script(
        &mut self,
        name: &str,
        body: &[Stmt],
        args: &[Value],
    ) -> Result<Value, Error> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::Message("script recursion too deep"));
        }
        self.depth += 1;
        let mut frame = self.vars.take_pooled_frame();
        fill_argument_frame(&mut frame, args);
        self.vars.push_frame(frame);
        let result = self.exec_block(body);
        self.vars.pop_block_to_pool();
        self.depth -= 1;
        match result {
            Ok(Signal::Return(v)) => Ok(v),
            Ok(Signal::Normal) | Ok(Signal::Exit) => Ok(Value::Real(0.0)),
            Ok(Signal::Break) | Ok(Signal::Continue) => Err(Error::Message(leak(format!(
                "break or continue escaped script {name}"
            )))),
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

thread_local! {
    /// The seventeen register names, interned once per thread. A script call
    /// used to `format!` all of them on every dispatch.
    static ARGUMENT_KEYS: [std::rc::Rc<str>; ARGUMENT_SLOTS + 1] = std::array::from_fn(|i| {
        if i == ARGUMENT_SLOTS {
            std::rc::Rc::from("argument_count")
        } else {
            std::rc::Rc::from(format!("argument{i}").as_str())
        }
    });
}

/// The `argument0..15` + `argument_count` frame a script call runs in. Keys are
/// shared handles, and missing arguments read 0 exactly as the runner's
/// zeroed buffer does.
pub fn argument_frame(args: &[Value]) -> Vec<(std::rc::Rc<str>, Value)> {
    let mut frame = Vec::with_capacity(ARGUMENT_SLOTS + 4);
    fill_argument_frame(&mut frame, args);
    frame
}

/// Fill `frame` (cleared first) with the argument registers for `args`.
/// Callers pass a pooled vector so a script call allocates nothing.
fn fill_argument_frame(frame: &mut Vec<(std::rc::Rc<str>, Value)>, args: &[Value]) {
    frame.clear();
    ARGUMENT_KEYS.with(|keys| {
        for i in 0..ARGUMENT_SLOTS {
            frame.push((
                std::rc::Rc::clone(&keys[i]),
                args.get(i).cloned().unwrap_or(Value::Real(0.0)),
            ));
        }
        frame.push((
            std::rc::Rc::clone(&keys[ARGUMENT_SLOTS]),
            Value::Real(args.len() as f64),
        ));
    });
    // Room for the locals a small script declares in the same frame.
    frame.reserve(ARGUMENT_SLOTS + 4 - frame.len());
}
