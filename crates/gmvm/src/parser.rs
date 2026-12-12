//! A recursive-descent parser with GML's precedence.
//!
//! Precedence, loosest first: `||`, `&&`, `|`, `^`, `&`, equality, relational,
//! shifts, additive, multiplicative, unary, postfix. Assignment is a statement
//! and associates to the right.

use crate::ast::{BinOp, Expr, Scope, Stmt, UnOp};
use crate::error::Error;
use crate::lexer::{lex, Kw, Tok, TokKind};

/// Recursive-descent parser over a pre-lexed token stream.
struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

/// Parse a whole program.
pub fn parse(src: &str) -> Result<Vec<Stmt>, Error> {
    let toks = lex(src)?;
    let mut p = Parser { toks, at: 0 };
    let mut out = Vec::new();
    while !p.at_end() {
        if p.eat_op(";") {
            continue;
        }
        out.push(p.statement()?);
    }
    Ok(out)
}

/// Parse one expression, for the action records that store parameters as GML
/// text: `Monkey.x+25` is evaluated in the instance's scope when the action runs.
pub fn parse_expression(src: &str) -> Result<Expr, Error> {
    let toks = lex(src)?;
    let mut p = Parser { toks, at: 0 };
    let e = p.expr()?;
    match p.peek() {
        TokKind::End => Ok(e),
        _ => Err(Error::Message("trailing tokens after expression")),
    }
}

impl Parser {
    fn peek(&self) -> &TokKind {
        &self.toks[self.at.min(self.toks.len() - 1)].kind
    }

    fn pos(&self) -> usize {
        self.toks[self.at.min(self.toks.len() - 1)].pos
    }

    fn at_end(&self) -> bool {
        matches!(self.peek(), TokKind::End)
    }

    fn bump(&mut self) -> TokKind {
        let k = self.toks[self.at.min(self.toks.len() - 1)].kind.clone();
        if self.at < self.toks.len() - 1 {
            self.at += 1;
        }
        k
    }

    fn eat_op(&mut self, op: &str) -> bool {
        if matches!(self.peek(), TokKind::Op(o) if *o == op) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: Kw) -> bool {
        if matches!(self.peek(), TokKind::Keyword(k) if *k == kw) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect_op(&mut self, op: &'static str) -> Result<(), Error> {
        if self.eat_op(op) {
            Ok(())
        } else {
            Err(Error::Parse {
                pos: self.pos(),
                what: format!("expected {op:?}, found {:?}", self.peek()),
            })
        }
    }

    fn err<T>(&self, what: impl Into<String>) -> Result<T, Error> {
        Err(Error::Parse {
            pos: self.pos(),
            what: what.into(),
        })
    }

    // ---- statements ----------------------------------------------------

    /// Parse one statement (also the entry point for a whole program).
    pub fn statement(&mut self) -> Result<Stmt, Error> {
        match self.peek().clone() {
            TokKind::Op("{") => self.block(),
            TokKind::Keyword(Kw::If) => self.if_stmt(),
            TokKind::Keyword(Kw::While) => {
                self.bump();
                let cond = self.condition()?;
                self.eat_kw(Kw::Do);
                let body = Box::new(self.statement()?);
                Ok(Stmt::While { cond, body })
            }
            TokKind::Keyword(Kw::Do) => {
                self.bump();
                let body = Box::new(self.statement()?);
                if !self.eat_kw(Kw::Until) {
                    return self.err("expected until");
                }
                let cond = self.condition()?;
                Ok(Stmt::DoUntil { body, cond })
            }
            TokKind::Keyword(Kw::For) => self.for_stmt(),
            TokKind::Keyword(Kw::Repeat) => {
                self.bump();
                let count = self.condition()?;
                let body = Box::new(self.statement()?);
                Ok(Stmt::Repeat { count, body })
            }
            TokKind::Keyword(Kw::Switch) => self.switch_stmt(),
            TokKind::Keyword(Kw::With) => {
                self.bump();
                let target = self.condition()?;
                self.eat_kw(Kw::Do);
                let body = Box::new(self.statement()?);
                Ok(Stmt::With { target, body })
            }
            TokKind::Keyword(Kw::Var) => {
                self.bump();
                let mut names = Vec::new();
                loop {
                    match self.bump() {
                        TokKind::Ident(n) => names.push(n),
                        other => {
                            return self.err(format!("expected a variable name, found {other:?}"))
                        }
                    }
                    if !self.eat_op(",") {
                        break;
                    }
                }
                self.eat_op(";");
                Ok(Stmt::Var(names))
            }
            TokKind::Keyword(Kw::GlobalVar) => {
                self.bump();
                let mut names = Vec::new();
                loop {
                    match self.bump() {
                        TokKind::Ident(n) => names.push(n),
                        other => {
                            return self.err(format!("expected a variable name, found {other:?}"))
                        }
                    }
                    if !self.eat_op(",") {
                        break;
                    }
                }
                self.eat_op(";");
                Ok(Stmt::GlobalVar(names))
            }
            TokKind::Keyword(Kw::Exit) => {
                self.bump();
                self.eat_op(";");
                Ok(Stmt::Exit)
            }
            TokKind::Keyword(Kw::Return) => {
                self.bump();
                let v = if matches!(self.peek(), TokKind::Op(";")) || self.at_end() {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.eat_op(";");
                Ok(Stmt::Return(v))
            }
            TokKind::Keyword(Kw::Break) => {
                self.bump();
                self.eat_op(";");
                Ok(Stmt::Break)
            }
            TokKind::Keyword(Kw::Continue) => {
                self.bump();
                self.eat_op(";");
                Ok(Stmt::Continue)
            }
            _ => self.statement_head(),
        }
    }

    fn block(&mut self) -> Result<Stmt, Error> {
        self.expect_op("{")?;
        let mut body = Vec::new();
        while !matches!(self.peek(), TokKind::Op("}")) {
            if self.at_end() {
                return self.err("unclosed block");
            }
            if self.eat_op(";") {
                continue;
            }
            body.push(self.statement()?);
        }
        self.expect_op("}")?;
        Ok(Stmt::Block(body))
    }

    fn if_stmt(&mut self) -> Result<Stmt, Error> {
        self.bump();
        let cond = self.condition()?;
        self.eat_kw(Kw::Then);
        let then = Box::new(self.statement()?);
        // `else` may follow a statement that ended with `;`; the trailing
        // semicolon belongs to the then-branch, so nothing extra to skip here.
        let els = if self.eat_kw(Kw::Else) {
            Some(Box::new(self.statement()?))
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els })
    }

    fn for_stmt(&mut self) -> Result<Stmt, Error> {
        self.bump();
        self.expect_op("(")?;
        let init = if matches!(self.peek(), TokKind::Op(";")) {
            None
        } else {
            Some(Box::new(self.assign_or_expr_with(false)?))
        };
        self.expect_op(";")?;
        let cond = if matches!(self.peek(), TokKind::Op(";")) {
            None
        } else {
            Some(self.expr()?)
        };
        self.expect_op(";")?;
        let step = if matches!(self.peek(), TokKind::Op(")")) {
            None
        } else {
            Some(Box::new(self.assign_or_expr_with(false)?))
        };
        self.expect_op(")")?;
        let body = Box::new(self.statement()?);
        Ok(Stmt::For {
            init,
            cond,
            step,
            body,
        })
    }

    fn switch_stmt(&mut self) -> Result<Stmt, Error> {
        self.bump();
        let value = self.condition()?;
        self.expect_op("{")?;
        let mut cases: Vec<(Option<Expr>, Vec<Stmt>)> = Vec::new();
        while !matches!(self.peek(), TokKind::Op("}")) {
            if self.at_end() {
                return self.err("unclosed switch");
            }
            let label = if self.eat_kw(Kw::Case) {
                let v = self.expr()?;
                self.expect_op(":")?;
                Some(v)
            } else if self.eat_kw(Kw::Default) {
                self.expect_op(":")?;
                None
            } else {
                return self.err("expected case or default");
            };
            let mut body = Vec::new();
            while !matches!(
                self.peek(),
                TokKind::Keyword(Kw::Case) | TokKind::Keyword(Kw::Default) | TokKind::Op("}")
            ) {
                if self.at_end() {
                    return self.err("unclosed switch");
                }
                if self.eat_op(";") {
                    continue;
                }
                body.push(self.statement()?);
            }
            cases.push((label, body));
        }
        self.expect_op("}")?;
        Ok(Stmt::Switch { value, cases })
    }

    /// An expression optionally in parentheses (`if (a) b`).
    fn condition(&mut self) -> Result<Expr, Error> {
        self.expr()
    }

    /// Statement level: an lvalue followed by an assignment operator, or an
    /// expression. The operand is parsed with postfix first so a following `=`
    /// is assignment here and equality one level down.
    fn statement_head(&mut self) -> Result<Stmt, Error> {
        let lhs = self.postfix()?;
        self.assign_tail(lhs, true)
    }

    /// `eat_semi` is false inside a `for` header, where the clause's own
    /// terminator is consumed by the caller.
    fn assign_or_expr_with(&mut self, eat_semi: bool) -> Result<Stmt, Error> {
        let lhs = self.postfix()?;
        self.assign_tail_after(lhs, eat_semi)
    }

    fn assign_tail(&mut self, lhs: Expr, eat_semi: bool) -> Result<Stmt, Error> {
        self.assign_tail_after(lhs, eat_semi)
    }

    fn assign_tail_after(&mut self, lhs: Expr, eat_semi: bool) -> Result<Stmt, Error> {
        let op = match self.peek() {
            TokKind::Op("=") => Some(None),
            TokKind::Op(":=") => Some(None),
            TokKind::Op("+=") => Some(Some(BinOp::Add)),
            TokKind::Op("-=") => Some(Some(BinOp::Sub)),
            TokKind::Op("*=") => Some(Some(BinOp::Mul)),
            TokKind::Op("/=") => Some(Some(BinOp::Div)),
            TokKind::Op("|=") => Some(Some(BinOp::BOr)),
            TokKind::Op("&=") => Some(Some(BinOp::BAnd)),
            TokKind::Op("^=") => Some(Some(BinOp::BXor)),
            _ => None,
        };
        if let Some(compound) = op {
            self.bump();
            let value = self.expr()?;
            if eat_semi {
                self.eat_op(";");
            }
            return Ok(Stmt::Assign {
                target: lhs,
                op: compound,
                value,
            });
        }
        // No assignment operator: carry on as an expression.
        let lhs = self.binary_from(lhs, 0)?;
        if eat_semi {
            self.eat_op(";");
        }
        if matches!(lhs, Expr::Call { .. }) {
            Ok(Stmt::Expr(lhs))
        } else {
            self.err("statement expected (a call, an assignment or a keyword)")
        }
    }

    // ---- expressions ---------------------------------------------------

    /// Parse one expression at the lowest precedence.
    pub fn expr(&mut self) -> Result<Expr, Error> {
        self.binary(0)
    }

    fn binding_power(op: &str) -> Option<(u8, BinOp)> {
        Some(match op {
            "||" => (1, BinOp::Or),
            "&&" => (2, BinOp::And),
            // `xor` is the word form: logical, distinct from bitwise `^`.
            "xor" => (2, BinOp::Xor),
            "|" => (3, BinOp::BOr),
            "^" => (4, BinOp::BXor),
            "&" => (5, BinOp::BAnd),
            // Inside an expression the single `=` is equality, exactly as the
            // runner's binary dispatch treats 0x65; assignment is a statement.
            "=" | "==" => (6, BinOp::Eq),
            "!=" | "<>" => (6, BinOp::Ne),
            "<" => (7, BinOp::Lt),
            "<=" => (7, BinOp::Le),
            ">" => (7, BinOp::Gt),
            ">=" => (7, BinOp::Ge),
            "<<" => (8, BinOp::Shl),
            ">>" => (8, BinOp::Shr),
            "+" => (9, BinOp::Add),
            "-" => (9, BinOp::Sub),
            "*" => (10, BinOp::Mul),
            "/" => (10, BinOp::Div),
            "div" => (10, BinOp::IntDiv),
            "mod" => (10, BinOp::Mod),
            _ => return None,
        })
    }

    fn binary(&mut self, min_bp: u8) -> Result<Expr, Error> {
        let lhs = self.unary()?;
        self.binary_from(lhs, min_bp)
    }

    fn binary_from(&mut self, mut lhs: Expr, min_bp: u8) -> Result<Expr, Error> {
        loop {
            let (bp, op) = match self.peek() {
                TokKind::Op(o) => match Self::binding_power(o) {
                    Some(v) => v,
                    None => break,
                },
                _ => break,
            };
            if bp < min_bp {
                break;
            }
            self.bump();
            let rhs = self.binary(bp + 1)?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, Error> {
        if let TokKind::Op(o) = self.peek().clone() {
            let op = match o {
                "!" => Some(UnOp::Not),
                "-" => Some(UnOp::Neg),
                "+" => Some(UnOp::Plus),
                "~" => Some(UnOp::BNot),
                _ => None,
            };
            if let Some(op) = op {
                self.bump();
                let rhs = Box::new(self.unary()?);
                return Ok(Expr::Unary { op, rhs });
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, Error> {
        let mut e = self.primary()?;
        loop {
            if self.eat_op("[") {
                let mut idx = Vec::new();
                if !matches!(self.peek(), TokKind::Op("]")) {
                    loop {
                        idx.push(self.expr()?);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                }
                self.expect_op("]")?;
                e = match e {
                    Expr::Var { name, scope, index } => {
                        let mut all = index;
                        all.extend(idx);
                        Expr::Var {
                            name,
                            scope,
                            index: all,
                        }
                    }
                    Expr::ObjectVar {
                        object,
                        field,
                        index,
                    } => {
                        let mut all = index;
                        all.extend(idx);
                        Expr::ObjectVar {
                            object,
                            field,
                            index: all,
                        }
                    }
                    other => Expr::Var {
                        name: format!("{other:?}"),
                        scope: Scope::Default,
                        index: idx,
                    },
                };
                continue;
            }
            break;
        }
        Ok(e)
    }

    fn primary(&mut self) -> Result<Expr, Error> {
        match self.bump() {
            TokKind::Num(n) => Ok(Expr::Num(n)),
            TokKind::Str(s) => Ok(Expr::Str(s.into())),
            TokKind::Op("(") => {
                let e = self.expr()?;
                self.expect_op(")")?;
                Ok(e)
            }
            TokKind::Ident(name) => {
                // Call?
                if matches!(self.peek(), TokKind::Op("(")) {
                    self.bump();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), TokKind::Op(")")) {
                        loop {
                            args.push(self.expr()?);
                            if !self.eat_op(",") {
                                break;
                            }
                        }
                    }
                    self.expect_op(")")?;
                    return Ok(Expr::Call { name, args });
                }
                // Accessor: self/other/global, or an object name.
                if self.eat_op(".") {
                    let scope = match name.as_str() {
                        "self" => Some(Scope::Self_),
                        "other" => Some(Scope::Other),
                        "global" => Some(Scope::Global),
                        _ => None,
                    };
                    let field = match self.bump() {
                        TokKind::Ident(f) => f,
                        other => return self.err(format!("expected a field, found {other:?}")),
                    };
                    return Ok(match scope {
                        Some(scope) => Expr::Var {
                            name: field,
                            scope,
                            index: Vec::new(),
                        },
                        None => Expr::ObjectVar {
                            object: name,
                            field,
                            index: Vec::new(),
                        },
                    });
                }
                Ok(Expr::Var {
                    name,
                    scope: Scope::Default,
                    index: Vec::new(),
                })
            }
            other => self.err(format!("expression expected, found {other:?}")),
        }
    }
}
