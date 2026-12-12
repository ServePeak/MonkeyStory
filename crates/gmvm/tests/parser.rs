//! Task 3: the parser. Statements and precedence.

use gmvm::ast::{BinOp, Expr, Scope, Stmt};
use gmvm::parser::parse;

fn expr(src: &str) -> Expr {
    // Wrap in an assignment so a bare expression is a statement.
    match parse(&format!("__x = {src};")).expect("parses").remove(0) {
        Stmt::Assign { value, .. } => value,
        other => panic!("not an assignment: {other:?}"),
    }
}

fn num(n: f64) -> Expr {
    Expr::Num(n)
}

fn var(name: &str) -> Expr {
    Expr::Var {
        name: name.into(),
        scope: Scope::Default,
        index: Vec::new(),
    }
}

#[test]
fn multiplication_binds_tighter_than_addition() {
    assert_eq!(
        expr("1 + 2 * 3"),
        Expr::Binary {
            op: BinOp::Add,
            lhs: Box::new(num(1.0)),
            rhs: Box::new(Expr::Binary {
                op: BinOp::Mul,
                lhs: Box::new(num(2.0)),
                rhs: Box::new(num(3.0))
            })
        }
    );
}

#[test]
fn comparisons_bind_tighter_than_logical_and() {
    assert_eq!(
        expr("1 < 2 && 2 < 3"),
        Expr::Binary {
            op: BinOp::And,
            lhs: Box::new(Expr::Binary {
                op: BinOp::Lt,
                lhs: Box::new(num(1.0)),
                rhs: Box::new(num(2.0))
            }),
            rhs: Box::new(Expr::Binary {
                op: BinOp::Lt,
                lhs: Box::new(num(2.0)),
                rhs: Box::new(num(3.0))
            }),
        }
    );
}

#[test]
fn assignment_statements_parse() {
    let s = parse("a = 1;").elif_ok();
    assert_eq!(
        s,
        vec![Stmt::Assign {
            target: var("a"),
            op: None,
            value: num(1.0)
        }]
    );
    assert_eq!(
        parse("a += 2;").unwrap(),
        vec![Stmt::Assign {
            target: var("a"),
            op: Some(BinOp::Add),
            value: num(2.0)
        }]
    );
}

trait ElifOk {
    fn elif_ok(self) -> Vec<Stmt>;
}
impl ElifOk for Result<Vec<Stmt>, gmvm::error::Error> {
    fn elif_ok(self) -> Vec<Stmt> {
        self.expect("parses")
    }
}

#[test]
fn control_flow_statements_parse() {
    let s = parse("if a then b = 1 else b = 2;").unwrap();
    assert!(matches!(&s[0], Stmt::If { els: Some(_), .. }), "{s:?}");

    let s = parse("while a do { b += 1; }").unwrap();
    assert!(matches!(&s[0], Stmt::While { .. }), "{s:?}");

    let s = parse("do { b += 1; } until b > 10;").unwrap();
    assert!(matches!(&s[0], Stmt::DoUntil { .. }), "{s:?}");

    let s = parse("for (i = 0; i < 10; i += 1) { b += i; }").unwrap();
    let Stmt::For {
        init, cond, step, ..
    } = &s[0]
    else {
        panic!("{s:?}")
    };
    assert!(init.is_some() && cond.is_some() && step.is_some());

    let s = parse("repeat (3) { b += 1; }").unwrap();
    assert!(matches!(&s[0], Stmt::Repeat { .. }), "{s:?}");

    let s = parse("switch (x) { case 1: break; case \"a\": break; default: break; }").unwrap();
    let Stmt::Switch { cases, .. } = &s[0] else {
        panic!("{s:?}")
    };
    assert_eq!(cases.len(), 3);
    assert!(cases[2].0.is_none(), "the last case is default");

    let s = parse("with (Monkey) { x += 1; }").unwrap();
    assert!(matches!(&s[0], Stmt::With { .. }), "{s:?}");
}

#[test]
fn declarations_parse() {
    assert_eq!(
        parse("var a, b;").unwrap(),
        vec![Stmt::Var(vec!["a".into(), "b".into()])]
    );
    assert_eq!(
        parse("globalvar g;").unwrap(),
        vec![Stmt::GlobalVar(vec!["g".into()])]
    );
}

#[test]
fn arrays_accessors_and_calls_parse() {
    assert_eq!(
        parse("a[3] = 1;").unwrap(),
        vec![Stmt::Assign {
            target: Expr::Var {
                name: "a".into(),
                scope: Scope::Default,
                index: vec![num(3.0)]
            },
            op: None,
            value: num(1.0)
        }]
    );
    assert_eq!(
        expr("a[3, 4]"),
        Expr::Var {
            name: "a".into(),
            scope: Scope::Default,
            index: vec![num(3.0), num(4.0)]
        }
    );
    assert_eq!(
        expr("self.x"),
        Expr::Var {
            name: "x".into(),
            scope: Scope::Self_,
            index: vec![]
        }
    );
    assert_eq!(
        expr("other.y"),
        Expr::Var {
            name: "y".into(),
            scope: Scope::Other,
            index: vec![]
        }
    );
    // An object accessor: the dot prefix names an object, not a scope keyword.
    assert_eq!(
        expr("Monkey.fakemp"),
        Expr::ObjectVar {
            object: "Monkey".into(),
            field: "fakemp".into(),
            index: vec![]
        }
    );
    assert_eq!(
        expr("f()"),
        Expr::Call {
            name: "f".into(),
            args: vec![]
        }
    );
    assert_eq!(
        expr("f(1, g(2))"),
        Expr::Call {
            name: "f".into(),
            args: vec![
                num(1.0),
                Expr::Call {
                    name: "g".into(),
                    args: vec![num(2.0)]
                }
            ]
        }
    );
}

#[test]
fn an_unclosed_block_is_a_typed_error() {
    let err = parse("{ a = 1;").unwrap_err();
    assert!(format!("{err}").contains("unclosed block"), "{err}");
}
