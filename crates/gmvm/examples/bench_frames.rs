//! Synthetic scope benchmark: the `argument0..16` frame a script call builds
//! and reads, without the shipped executable.
//!
//!   cargo run -p gmvm --example bench_frames --release

use gmvm::host::{Host, Who};
use gmvm::interp::argument_frame;
use gmvm::scope::Scope;
use gmvm::value::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, _layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.fetch_add(new_size, Ordering::Relaxed);
        System.realloc(ptr, _layout, new_size)
    }
}

#[global_allocator]
static A: Counting = Counting;

struct NoHost;

impl Host for NoHost {
    fn instance_get(
        &mut self,
        _: Who,
        _: &str,
        _: Option<u32>,
    ) -> Result<Option<Value>, gmvm::error::Error> {
        Ok(None)
    }
    fn instance_set(
        &mut self,
        _: Who,
        _: &str,
        _: Option<u32>,
        _: Value,
    ) -> Result<bool, gmvm::error::Error> {
        Ok(false)
    }
    fn call(&mut self, _: &str, _: &[Value]) -> Result<Value, gmvm::error::Error> {
        Ok(Value::Real(0.0))
    }
    fn select(&mut self, _: &Value) -> Result<Vec<i32>, gmvm::error::Error> {
        Ok(Vec::new())
    }
    fn enter_instance(&mut self, _: i32) {}
    fn leave_instance(&mut self) {}
}

fn main() {
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000);
    let mut host = NoHost;
    let args = [Value::Real(1.0), Value::Real(2.0), Value::Real(3.0)];
    let mut acc = 0.0;

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        let mut scope = Scope::new();
        scope.push_frame(argument_frame(&args));
        // A script body touches a handful of its arguments and a local.
        scope.declare_local(&["total".to_string()]);
        let mut sum = 0.0;
        for name in ["argument0", "argument1", "argument2", "argument3", "total"] {
            if let Ok(Value::Real(v)) = scope.get(name, None, Who::Self_, &mut host) {
                sum += v;
            }
        }
        scope
            .set("total", None, Who::Self_, &mut host, Value::Real(sum))
            .ok();
        acc += sum;
        scope.pop_block();
    }
    let elapsed = start.elapsed();
    let allocated = ALLOCATED.load(Ordering::Relaxed);
    std::hint::black_box(acc);

    println!(
        "{} script calls: {:.1} us total, {:.3} us/call, {} B/call allocated",
        runs,
        elapsed.as_secs_f64() * 1e6,
        elapsed.as_secs_f64() * 1e6 / runs as f64,
        allocated / runs,
    );
}
