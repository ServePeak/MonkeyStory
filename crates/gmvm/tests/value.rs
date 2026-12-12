//! Task 1: value semantics. Truth is `>= 0.5` (0.5f at VA 0x528014).

use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}
fn s(v: &str) -> Value {
    Value::Str(v.into())
}

#[test]
fn truth_is_at_least_one_half() {
    assert!(r(0.5).truth().unwrap());
    assert!(!r(0.4999).truth().unwrap());
    assert!(!r(0.0).truth().unwrap());
    assert!(!r(-1.0).truth().unwrap());
    assert!(r(1.0).truth().unwrap());
    // A string is not a condition: the runner reports a type error.
    assert!(s("x").truth().is_err());
}

#[test]
fn arithmetic_is_real_and_plus_concatenates_strings() {
    assert_eq!(r(1.0).add(&r(2.0)).unwrap(), r(3.0));
    assert_eq!(s("a").add(&s("b")).unwrap(), s("ab"));
    assert!(r(1.0).add(&s("b")).is_err());
    assert!(s("a").sub(&r(1.0)).is_err());
    assert_eq!(r(3.0).mul(&r(2.0)).unwrap(), r(6.0));
    assert_eq!(r(2.0).div_real(&r(4.0)).unwrap(), r(0.5));
}

#[test]
fn comparisons_use_the_runners_epsilon_and_nan_rules() {
    let nan = Value::Real(f64::NAN);
    assert_eq!(
        r(1.0).equal(&r(1.0 + 1e-14)).unwrap(),
        r(1.0),
        "within epsilon is equal"
    );
    assert_eq!(r(1.0).equal(&r(1.0 + 1e-11)).unwrap(), r(0.0));
    assert_eq!(r(1.0).less(&r(1.0 + 1e-11)).unwrap(), r(1.0));
    assert_eq!(nan.equal(&r(0.0)).unwrap(), r(0.0));
    assert_eq!(nan.less(&r(0.0)).unwrap(), r(0.0));
    assert_eq!(nan.greater(&r(0.0)).unwrap(), r(0.0));
    assert_eq!(nan.not_equal(&r(0.0)).unwrap(), r(1.0));
}

#[test]
fn real_division_by_zero_is_a_typed_error() {
    assert_eq!(
        r(1.0).div_real(&r(0.0)),
        Err(gmvm::error::Error::DivisionByZero)
    );
    assert_eq!(r(1.0).div(&r(0.0)), Err(gmvm::error::Error::DivisionByZero));
    assert_eq!(
        r(1.0).modulo(&r(0.0)),
        Err(gmvm::error::Error::DivisionByZero)
    );
    assert_eq!(r(1.0).div_real(&r(4.0)), Ok(r(0.25)));
}

#[test]
fn div_truncates_toward_zero_and_mod_keeps_the_dividend_sign() {
    assert_eq!(r(3.0).div(&r(2.0)).unwrap(), r(1.0));
    assert_eq!(r(-3.0).div(&r(2.0)).unwrap(), r(-1.0));
    assert_eq!(r(-3.0).modulo(&r(2.0)).unwrap(), r(-1.0));
    assert_eq!(r(3.0).modulo(&r(-2.0)).unwrap(), r(1.0));
}

#[test]
fn comparisons_yield_one_or_zero() {
    assert_eq!(r(1.0).less(&r(2.0)).unwrap(), r(1.0));
    assert_eq!(r(2.0).less(&r(2.0)).unwrap(), r(0.0));
    assert_eq!(r(1.0).equal(&r(1.0)).unwrap(), r(1.0));
    // Strings compare by value; mixing types is an error.
    assert_eq!(s("a").less(&s("b")).unwrap(), r(1.0));
    assert_eq!(s("a").equal(&s("a")).unwrap(), r(1.0));
    assert!(r(1.0).less(&s("b")).is_err());
}

#[test]
fn logical_operators_are_arithmetic_on_reals() {
    // The runner evaluates && and || with the binary operator table and
    // short-circuits nowhere: both sides are evaluated as values.
    assert_eq!(r(1.0).and_(&r(0.0)).unwrap(), r(0.0));
    assert_eq!(r(2.0).and_(&r(3.0)).unwrap(), r(1.0));
    assert_eq!(r(0.0).or_(&r(0.0)).unwrap(), r(0.0));
    assert_eq!(r(0.0).or_(&r(5.0)).unwrap(), r(1.0));
}

/// The word `xor` is logical; `^` is the bitwise form. Using bxor for both
/// made `1 xor 2` answer 3 instead of 0.
#[test]
fn word_xor_is_logical_and_caret_is_bitwise() {
    assert_eq!(r(1.0).xor(&r(2.0)).unwrap(), r(0.0));
    assert_eq!(r(1.0).xor(&r(0.0)).unwrap(), r(1.0));
    assert_eq!(r(0.25).xor(&r(0.75)).unwrap(), r(1.0));
    assert_eq!(r(11.0).bxor(&r(3.0)).unwrap(), r(8.0));
}

#[test]
fn bitwise_operators_convert_through_integers() {
    assert_eq!(r(240.0).band(&r(15.0)).unwrap(), r(0.0));
    assert_eq!(r(11.0).bxor(&r(3.0)).unwrap(), r(8.0));
    assert_eq!(r(1.0).shl(&r(4.0)).unwrap(), r(16.0));
}
