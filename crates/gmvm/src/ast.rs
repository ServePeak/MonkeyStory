//! The syntax tree.

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    /// Bare name: resolved by the scope rules (self, then globals).
    Default,
    Self_,
    Other,
    Global,
}

/// Binary operators, in the parser's precedence-table groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
    And,
    Or,
    Xor,
    BAnd,
    BOr,
    BXor,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

/// Unary operators (`!`, `-`, `+`, `~`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
    Plus,
    BNot,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    /// The literal already owns the value it evaluates to, so a string
    /// literal is a refcount bump per evaluation, not a fresh copy.
    Str(std::rc::Rc<str>),
    Var {
        name: String,
        scope: Scope,
        /// Array subscripts; `[r, c]` is two.
        index: Vec<Expr>,
    },
    Unary {
        op: UnOp,
        rhs: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
    /// `Object.field`: a field of another object's instance. The runner resolves
    /// the dot prefix against the object table, not the instance scope.
    ObjectVar {
        object: String,
        field: String,
        index: Vec<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Block(Vec<Stmt>),
    If {
        cond: Expr,
        then: Box<Stmt>,
        els: Option<Box<Stmt>>,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    DoUntil {
        body: Box<Stmt>,
        cond: Expr,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Box<Stmt>,
    },
    Repeat {
        count: Expr,
        body: Box<Stmt>,
    },
    Switch {
        value: Expr,
        cases: Vec<(Option<Expr>, Vec<Stmt>)>,
    },
    With {
        target: Expr,
        body: Box<Stmt>,
    },
    Var(Vec<String>),
    GlobalVar(Vec<String>),
    Assign {
        target: Expr,
        op: Option<BinOp>,
        value: Expr,
    },
    Expr(Expr),
    Exit,
    Return(Option<Expr>),
    Break,
    Continue,
}
