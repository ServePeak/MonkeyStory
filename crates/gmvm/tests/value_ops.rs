//! Value arithmetic and comparison semantics, matching the runner's x87
//! behaviour: epsilon comparisons, truncating integer division, `fmod`
//! remainders and the DivisionByZero error instead of infinities.

use gmvm::error::Error;
use gmvm::value::Value;

fn real(v: f64) -> Value {
    Value::Real(v)
}

fn text(s: &str) -> Value {
    Value::Str(s.into())
}

fn truthy(v: &Value) -> bool {
    matches!(v, Value::Real(x) if *x != 0.0)
}

/// Kills: division producing infinity. The runner blocks on zero divisors
/// with "Division by 0." (`FUN_005265a4`) for `/`, `div` and `mod` alike.
#[test]
fn division_by_zero_is_an_error_not_infinity() {
    assert_eq!(real(1.0).div_real(&real(0.0)), Err(Error::DivisionByZero));
    assert_eq!(real(1.0).div(&real(0.0)), Err(Error::DivisionByZero));
    assert_eq!(real(1.0).modulo(&real(0.0)), Err(Error::DivisionByZero));
    // A negative zero divisor is still zero.
    assert_eq!(real(1.0).div_real(&real(-0.0)), Err(Error::DivisionByZero));
}

/// Kills: `div` rounding instead of truncating toward zero (x87 `idiv`
/// semantics: -7 div 2 is -3, not -4).
#[test]
fn integer_division_truncates_toward_zero() {
    assert_eq!(real(7.0).div(&real(2.0)), Ok(real(3.0)));
    assert_eq!(real(-7.0).div(&real(2.0)), Ok(real(-3.0)));
    assert_eq!(real(7.0).div(&real(-2.0)), Ok(real(-3.0)));
    assert_eq!(
        real(7.5).div(&real(2.0)),
        Ok(real(3.0)),
        "operands truncate first"
    );
}

/// Kills: `mod` taking the divisor's sign (Rust `%` on floats is `fmod`,
/// which keeps the dividend's sign — the runner's behaviour).
#[test]
fn modulo_keeps_the_dividend_sign() {
    assert_eq!(real(-7.0).modulo(&real(3.0)), Ok(real(-1.0)));
    assert_eq!(real(7.0).modulo(&real(-3.0)), Ok(real(1.0)));
    assert_eq!(real(7.5).modulo(&real(2.0)), Ok(real(1.5)));
}

/// Kills: exact float comparison. The runner compares against an x87
/// epsilon (±1e-13), so near-equal computed reals compare equal.
#[test]
fn comparisons_use_the_runner_epsilon() {
    // 1e-14 apart: inside the epsilon band.
    assert!(truthy(&real(1.0).equal(&real(1.0 + 1e-14)).unwrap()));
    assert!(!truthy(&real(1.0).less(&real(1.0 + 1e-14)).unwrap()));
    // 1e-12 apart: outside the band, a real ordering.
    assert!(truthy(&real(1.0).less(&real(1.0 + 1e-12)).unwrap()));
    assert!(!truthy(&real(1.0).equal(&real(1.0 + 1e-12)).unwrap()));
}

/// Kills: NaN comparing equal to itself (or ordered). An unordered
/// difference makes every comparison false except `!=`.
#[test]
fn nan_is_unordered_and_only_unequal() {
    let nan = real(f64::NAN);
    assert!(!truthy(&nan.equal(&nan).unwrap()));
    assert!(truthy(&nan.not_equal(&nan).unwrap()));
    assert!(!truthy(&nan.less(&real(1.0)).unwrap()));
    assert!(!truthy(&nan.greater(&real(1.0)).unwrap()));
    assert!(!truthy(&nan.less_eq(&nan).unwrap()));
}

/// Kills: strings comparing by content length or locale instead of bytes.
/// The runner compares the byte strings exactly.
#[test]
fn strings_compare_by_bytes() {
    assert!(truthy(&text("abc").less(&text("abd")).unwrap()));
    assert!(truthy(&text("abc").equal(&text("abc")).unwrap()));
    assert!(!truthy(&text("abc").equal(&text("abcd")).unwrap()));
    assert!(truthy(&text("b").greater(&text("abc")).unwrap()));
}

/// Kills: mixed-type arithmetic silently coercing. Number op string is a
/// type error, never a guessed conversion.
#[test]
fn mixed_arithmetic_is_a_type_error() {
    assert_eq!(real(1.0).add(&text("1")), Err(Error::Type));
    assert_eq!(text("1").mul(&real(2.0)), Err(Error::Type));
    assert_eq!(real(1.0).less(&text("a")), Err(Error::Type));
}

/// Kills: truthiness treating any nonzero string content as true. Numbers
/// are true from 0.5 up (the runner's `>= 0.5` test); strings never coerce.
#[test]
fn truth_threshold_is_one_half() {
    assert_eq!(real(0.5).truth(), Ok(true));
    assert_eq!(real(0.49).truth(), Ok(false));
    assert_eq!(real(-3.0).truth(), Ok(false));
    assert_eq!(text("x").truth(), Err(Error::Type));
}
