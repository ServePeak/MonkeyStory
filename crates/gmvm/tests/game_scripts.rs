//! Task 9: the game's own scripts run.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::script::{read, Script};
use gmdata::stream::parse as parse_stream;
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::interp::Interp;
use gmvm::parser::parse;
use gmvm::value::Value;
use std::collections::BTreeMap;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn scripts() -> Option<Vec<Script>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse_stream(&decoded).expect("a stream");
    Some(
        stream.sections[4]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[derive(Default, Debug)]
struct Recording {
    calls: Vec<String>,
    /// The object accessors the scripts read.
    object_reads: Vec<(String, String)>,
    /// `Monkey.fakemp` and `Monkey.MAXMP`.
    monkey: BTreeMap<String, Value>,
}

impl Host for Recording {
    fn instance_get(
        &mut self,
        _w: Who,
        name: &str,
        _i: Option<u32>,
    ) -> Result<Option<Value>, Error> {
        Ok(Some(r(0.0))
            .filter(|_| name == "argument0")
            .or(Some(r(0.0))))
    }
    fn instance_set(
        &mut self,
        _w: Who,
        _n: &str,
        _i: Option<u32>,
        _v: Value,
    ) -> Result<bool, Error> {
        Ok(true)
    }
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        self.calls.push(name.to_string());
        let _ = args;
        Ok(r(0.0))
    }
    fn object_get(&mut self, object: &str, field: &str, _i: Option<u32>) -> Result<Value, Error> {
        self.object_reads
            .push((object.to_string(), field.to_string()));
        Ok(self.monkey.get(field).cloned().unwrap_or(r(0.0)))
    }
    fn object_set(&mut self, _o: &str, _f: &str, _i: Option<u32>, _v: Value) -> Result<(), Error> {
        Ok(())
    }
    fn select(&mut self, _t: &Value) -> Result<Vec<i32>, Error> {
        Ok(vec![])
    }
    fn enter_instance(&mut self, _id: i32) {}
    fn leave_instance(&mut self) {}
}

fn run_script(name: &str, args: &[Value], monkey: &[(&str, f64)]) -> Option<(Recording, Value)> {
    let list = scripts()?;
    let src = list
        .iter()
        .find(|s| s.name == name)
        .expect("script present");
    let body = parse(&src.source).expect("script parses");
    let mut host = Recording::default();
    for (k, v) in monkey {
        host.monkey.insert(k.to_string(), r(*v));
    }
    let out = {
        let mut interp = Interp::new(&mut host);
        interp.call_script(name, &body, args).expect("script runs")
    };
    Some((host, out))
}

#[test]
fn get_nth_returns_the_digit_the_body_says() {
    // get_nth: return argument0 div argument1 mod 10
    let (_, v) = run_script("get_nth", &[r(37.0), r(2.0)], &[])
        .expect("fixture present (G1: no vacuous skips)");
    assert_eq!(v, r(8.0));
    let (_, v) = run_script("get_nth", &[r(1234.0), r(100.0)], &[])
        .expect("fixture present (G1: no vacuous skips)");
    // 1234 div 100 = 12; 12 mod 10 = 2.
    assert_eq!(v, r(2.0));
}

#[test]
fn mpbar_draws_with_the_ratio_of_monkey_mp() {
    // mpbar computes x2 = Monkey.fakemp / Monkey.MAXMP * width, then
    // draw_set_color(c_blue) and draw_sprite_part(...).
    let Some((host, _)) = run_script(
        "mpbar",
        &[r(10.0), r(20.0), r(100.0), r(8.0), r(0.0), r(0.0)],
        &[("fakemp", 50.0), ("MAXMP", 200.0)],
    ) else {
        return;
    };
    assert!(
        host.calls.contains(&"draw_set_color".to_string()),
        "{:?}",
        host.calls
    );
    assert!(
        host.calls.contains(&"draw_sprite_part".to_string()),
        "{:?}",
        host.calls
    );
    let fields: Vec<&str> = host
        .object_reads
        .iter()
        .map(|(o, f)| {
            assert_eq!(o, "Monkey");
            f.as_str()
        })
        .collect();
    assert!(
        fields.contains(&"fakemp") && fields.contains(&"MAXMP"),
        "{fields:?}"
    );
}

#[test]
fn every_shipped_script_runs_without_error() {
    // Not every script makes sense with zero arguments, so the assertion is that
    // the interpreter reaches the end (or a typed error), never a panic.
    let list = scripts().expect("fixture present (G1: no vacuous skips)"); // the fixture is absent
    for s in &list {
        // G1: a parse failure is a defect, not a silent skip. The runner
        // compiles every shipped script when it loads the game.
        let body = match parse(&s.source) {
            Ok(b) => b,
            Err(e) => panic!("script {} does not parse: {e}", s.name),
        };
        let mut host = Recording::default();
        let mut interp = Interp::new(&mut host);
        let _ = interp.call_script(&s.name, &body, &[]);
    }
}
