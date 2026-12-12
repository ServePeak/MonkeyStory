//! Task 6: control flow and signals.

use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::interp::Interp;
use gmvm::parser::parse;
use gmvm::value::Value;
use std::collections::BTreeMap;

fn r(v: f64) -> Value {
    Value::Real(v)
}

#[derive(Default, Debug)]
struct Fake {
    vars: BTreeMap<String, Value>,
    instances: Vec<i32>,
    current: Vec<i32>,
    enters: usize,
}

impl Host for Fake {
    fn instance_get(
        &mut self,
        _w: Who,
        name: &str,
        index: Option<u32>,
    ) -> Result<Option<Value>, Error> {
        Ok(Some(
            self.vars.get(&key(name, index)).cloned().unwrap_or(r(0.0)),
        ))
    }
    fn instance_set(
        &mut self,
        _w: Who,
        name: &str,
        index: Option<u32>,
        v: Value,
    ) -> Result<bool, Error> {
        self.vars.insert(key(name, index), v);
        Ok(true)
    }
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        match name {
            "echo" => Ok(args.first().cloned().unwrap_or(r(0.0))),
            _ => Ok(r(0.0)),
        }
    }
    fn select(&mut self, _t: &Value) -> Result<Vec<i32>, Error> {
        Ok(self.instances.clone())
    }
    fn enter_instance(&mut self, id: i32) {
        self.enters += 1;
        self.current.push(id);
    }
    fn leave_instance(&mut self) {
        self.current.pop();
    }
}

fn key(n: &str, idx: Option<u32>) -> String {
    match idx {
        None => n.to_string(),
        Some(i) => format!("{n}[{i}]"),
    }
}

fn run(src: &str) -> Result<(Value, Fake), Error> {
    let prog = parse(src)?;
    let mut host = Fake::default();
    let v = {
        let mut interp = Interp::new(&mut host);
        interp.run(&prog)?
    };
    Ok((v, host))
}

#[test]
fn loops_run_and_break_and_continue() {
    let (_, host) = run("i = 0; while i < 5 { i += 1; };").unwrap();
    assert_eq!(host.vars["i"], r(5.0));

    let (_, host) = run("i = 0; while 1 { i += 1; if i > 3 then break; };").unwrap();
    assert_eq!(host.vars["i"], r(4.0));

    let (_, host) =
        run("s = 0; for (i = 0; i < 5; i += 1) { if i == 2 then continue; s += i; };").unwrap();
    assert_eq!(host.vars["s"], r(8.0), "0+1+3+4");

    let (_, host) = run("i = 0; do { i += 1; } until i >= 3;").unwrap();
    assert_eq!(host.vars["i"], r(3.0), "do-until runs once first");

    let (_, host) = run("i = 0; repeat (4) { i += 2; };").unwrap();
    assert_eq!(host.vars["i"], r(8.0));
}

#[test]
fn exit_ends_the_program_and_return_yields_a_value() {
    let (_, host) = run("i = 0; exit; i = 9;").unwrap();
    // The assignment before exit happened; the one after did not.
    assert_eq!(host.vars.get("i"), Some(&r(0.0)));
    let (v, _) = run("return 7;").unwrap();
    assert_eq!(v, r(7.0));
}

#[test]
fn switch_falls_through_and_compares_strings_by_value() {
    let (_, host) = run(r#"x = 2; r = 0; switch (x) { case 1: r = 10; case 2: r = 20; case 3: r = 30; break; default: r = 99; };"#).unwrap();
    assert_eq!(host.vars["r"], r(30.0), "case 2 falls into case 3");

    let (_, host) = run(r#"s = "b"; r = 0; switch (s) { case "a": r = 1; break; case "b": r = 2; break; default: r = 3; };"#).unwrap();
    assert_eq!(host.vars["r"], r(2.0));

    let (_, host) =
        run("x = 5; r = 0; switch (x) { case 1: r = 1; break; default: r = 7; }").unwrap();
    assert_eq!(host.vars["r"], r(7.0));
}

#[test]
fn with_binds_self_for_each_selected_instance() {
    let prog = parse("with (all) { x += 1; }").unwrap();
    let mut host = Fake::default();
    host.instances = vec![1, 2, 3];
    {
        let mut interp = Interp::new(&mut host);
        interp.run(&prog).unwrap();
    }
    assert_eq!(host.enters, 3, "the body ran once per instance");
    assert!(host.current.is_empty(), "self is restored");
    assert_eq!(host.vars["x"], r(3.0), "three increments landed");
}

#[test]
fn a_string_condition_is_expression_expected() {
    let err = run(r#"if "x" then a = 1;"#).unwrap_err();
    assert_eq!(err, Error::ExpressionExpected);
}

#[test]
fn truth_is_at_least_one_half_in_control_flow_too() {
    let (_, host) = run("if 0.4 then a = 1 else a = 2;").unwrap();
    assert_eq!(host.vars["a"], r(2.0));
    let (_, host) = run("if 0.5 then a = 1 else a = 2;").unwrap();
    assert_eq!(host.vars["a"], r(1.0));
}
