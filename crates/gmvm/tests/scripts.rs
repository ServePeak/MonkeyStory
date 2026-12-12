//! Task 8: scripts as callable code.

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
    log: Vec<String>,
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
        self.log.push(format!("{name}/{args:?}"));
        Ok(r(args.len() as f64))
    }
    fn select(&mut self, _t: &Value) -> Result<Vec<i32>, Error> {
        Ok(vec![])
    }
    fn enter_instance(&mut self, _id: i32) {}
    fn leave_instance(&mut self) {}
}

fn key(n: &str, idx: Option<u32>) -> String {
    match idx {
        None => n.to_string(),
        Some(i) => format!("{n}[{i}]"),
    }
}

/// Run `program` with the given scripts installed, returning the host so its
/// variables and call log can be inspected.
fn run_with(scripts: &[(&str, &str)], program: &str) -> (Fake, Result<(), Error>) {
    let mut host = Fake::default();
    let result = {
        let mut interp = Interp::new(&mut host);
        for (name, src) in scripts {
            interp.add_script(*name, parse(src).expect("script parses"));
        }
        interp
            .run(&parse(program).expect("program parses"))
            .map(|_| ())
    };
    (host, result)
}

#[test]
fn a_script_reads_its_arguments_and_missing_ones_are_zero() {
    // The game's own get_nth is `return argument0 div argument1 mod 10;`
    // 37 div 2 = 18; 18 mod 10 = 8.
    let (host, res) = run_with(
        &[("get_nth", "return argument0 div argument1 mod 10;")],
        "__x = get_nth(37, 2);",
    );
    res.unwrap();
    assert_eq!(host.vars["__x"], r(8.0));

    let (host, res) = run_with(
        &[("pad", "return argument0 + argument1 + argument2;")],
        "__y = pad(1, 2);",
    );
    res.unwrap();
    assert_eq!(host.vars["__y"], r(3.0), "argument2 reads 0");
}

#[test]
fn argument_count_comes_from_the_call_site() {
    let (host, res) = run_with(
        &[("counted", "return argument_count;")],
        "__n = counted(1, 2, 3);",
    );
    res.unwrap();
    assert_eq!(host.vars["__n"], r(3.0));
}

#[test]
fn scripts_call_scripts_and_recursion_terminates() {
    let (host, res) = run_with(
        &[
            (
                "fact",
                "if argument0 <= 1 then return 1; return argument0 * fact(argument0 - 1);",
            ),
            ("twice", "return double(argument0);"),
            ("double", "return argument0 * 2;"),
        ],
        "__a = fact(5); __b = twice(21);",
    );
    res.unwrap();
    assert_eq!(host.vars["__a"], r(120.0));
    assert_eq!(host.vars["__b"], r(42.0));
}

#[test]
fn a_script_wins_over_a_builtin_of_the_same_name() {
    let (host, res) = run_with(&[("abs", "return 99;")], "__a = abs(-5);");
    res.unwrap();
    assert_eq!(
        host.vars["__a"],
        r(99.0),
        "the script table is consulted first"
    );
}

#[test]
fn an_unknown_name_goes_to_the_host() {
    let (host, res) = run_with(&[], "__a = mystery(1, 2, 3);");
    res.unwrap();
    assert_eq!(
        host.log.last().unwrap(),
        "mystery/[Real(1.0), Real(2.0), Real(3.0)]"
    );
}
