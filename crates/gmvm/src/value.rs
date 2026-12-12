//! GML values: a real (f64) or a string, and nothing else.
//!
//! The runner's `Value` is 24 bytes with a type tag of 0 (real) or 1 (string),
//! a double and a `PAnsiChar`. A 32-bit build's `char` is one byte, so strings
//! here are the data's Latin-1 bytes; `Rc<str>` keeps copies cheap.
//!
//! Arithmetic semantics from `FUN_005265a4` (the binary operator table):
//! real-only except `+`, which concatenates two strings; comparisons produce
//! `1.0`/`0.0`; truth is `>= 0.5` (the `0.5f` at VA 0x528014, read by the `if`
//! handler `FUN_00527f28`).

use crate::error::Error;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
/// A GML value: a number, or a string. Numbers are the common case;
/// strings exist for the name/text builtins.
pub enum Value {
    /// A floating-point number (the runner's only numeric type).
    Real(f64),
    /// A string, shared so passing text around is a refcount bump.
    Str(Rc<str>),
}

impl Value {
    pub fn truth(&self) -> Result<bool, Error> {
        match self {
            Value::Real(v) => Ok(*v >= 0.5),
            Value::Str(_) => Err(Error::Type),
        }
    }

    fn both_real(&self, other: &Value) -> Result<(f64, f64), Error> {
        match (self, other) {
            (Value::Real(a), Value::Real(b)) => Ok((*a, *b)),
            _ => Err(Error::Type),
        }
    }

    fn cmp_real(&self, other: &Value) -> Result<std::cmp::Ordering, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal))
    }

    fn cmp_str(&self, other: &Value) -> Result<std::cmp::Ordering, Error> {
        match (self, other) {
            (Value::Str(a), Value::Str(b)) => Ok(a.as_bytes().cmp(b.as_bytes())),
            _ => Err(Error::Type),
        }
    }

    /// `+`: arithmetic on reals, concatenation on strings.
    pub fn add(&self, other: &Value) -> Result<Value, Error> {
        match (self, other) {
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a + b)),
            (Value::Str(a), Value::Str(b)) => {
                let mut s = String::with_capacity(a.len() + b.len());
                s.push_str(a);
                s.push_str(b);
                Ok(Value::Str(s.into()))
            }
            _ => Err(Error::Type),
        }
    }

    pub fn sub(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(Value::Real(a - b))
    }

    pub fn mul(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(Value::Real(a * b))
    }

    /// `/`: the real quotient. FUN_005265a4 checks the divisor before
    /// dividing and raises "Division by 0."; an unchecked IEEE division
    /// poisoned later comparisons with inf/NaN instead.
    pub fn div_real(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        if b == 0.0 {
            return Err(Error::DivisionByZero);
        }
        Ok(Value::Real(a / b))
    }

    /// `div`: integer division truncated toward zero (x87 idiv).
    pub fn div(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        if b == 0.0 {
            return Err(Error::DivisionByZero);
        }
        Ok(Value::Real((a as i64 / b as i64) as f64))
    }

    /// `mod`: the remainder keeps the dividend's sign, as `fmod` does.
    pub fn modulo(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        if b == 0.0 {
            return Err(Error::DivisionByZero);
        }
        Ok(Value::Real(a % b))
    }

    // FUN_005265a4 compares `a - b` against an x87 epsilon (±1e-13), and
    // every comparison with an unordered (NaN) difference is false except
    // `!=`. The old exact comparison took different branches for near-zero
    // computed reals and for NaN (which used to read as Equal).
    const CMP_EPS: f64 = 1e-13;

    fn condition_cmp(&self, other: &Value) -> Result<Option<std::cmp::Ordering>, Error> {
        use std::cmp::Ordering;
        match (self, other) {
            (Value::Real(a), Value::Real(b)) => {
                let d = *a - *b;
                if d.is_nan() {
                    Ok(None)
                } else if d > Self::CMP_EPS {
                    Ok(Some(Ordering::Greater))
                } else if d < -Self::CMP_EPS {
                    Ok(Some(Ordering::Less))
                } else {
                    Ok(Some(Ordering::Equal))
                }
            }
            (Value::Str(a), Value::Str(b)) => Ok(Some(a.as_bytes().cmp(b.as_bytes()))),
            _ => Err(Error::Type),
        }
    }

    pub fn less(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(
            self.condition_cmp(other)? == Some(std::cmp::Ordering::Less),
        ))
    }

    pub fn less_eq(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(matches!(
            self.condition_cmp(other)?,
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        )))
    }

    pub fn greater(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(
            self.condition_cmp(other)? == Some(std::cmp::Ordering::Greater),
        ))
    }

    pub fn greater_eq(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(matches!(
            self.condition_cmp(other)?,
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        )))
    }

    pub fn equal(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(
            self.condition_cmp(other)? == Some(std::cmp::Ordering::Equal),
        ))
    }

    pub fn not_equal(&self, other: &Value) -> Result<Value, Error> {
        Ok(bool_value(
            self.condition_cmp(other)? != Some(std::cmp::Ordering::Equal),
        ))
    }

    /// Levenshtein-free ordering: reals by value, strings by bytes.
    pub fn compare(&self, other: &Value) -> Result<std::cmp::Ordering, Error> {
        match (self, other) {
            (Value::Real(_), Value::Real(_)) => self.cmp_real(other),
            (Value::Str(_), Value::Str(_)) => self.cmp_str(other),
            _ => Err(Error::Type),
        }
    }

    /// `&&`: a logical AND that yields 1.0 or 0.0 from the operands' truth.
    pub fn and_(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(bool_value(a >= 0.5 && b >= 0.5))
    }

    pub fn or_(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(bool_value(a >= 0.5 || b >= 0.5))
    }

    /// GML's word `xor`: logical exclusive-or on the operands' truth values.
    /// The `^` operator is the bitwise form (`bxor`).
    pub fn xor(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
        Ok(bool_value((a >= 0.5) ^ (b >= 0.5)))
    }

    fn both_int(&self, other: &Value) -> Result<(i64, i64), Error> {
        let (a, b) = self.both_real(other)?;
        Ok((a as i64, b as i64))
    }

    pub fn band(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_int(other)?;
        Ok(Value::Real((a & b) as f64))
    }

    pub fn bor(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_int(other)?;
        Ok(Value::Real((a | b) as f64))
    }

    pub fn bxor(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_int(other)?;
        Ok(Value::Real((a ^ b) as f64))
    }

    pub fn shl(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_int(other)?;
        Ok(Value::Real((a << (b as u32 & 63)) as f64))
    }

    pub fn shr(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_int(other)?;
        Ok(Value::Real((a >> (b as u32 & 63)) as f64))
    }
}

fn bool_value(b: bool) -> Value {
    Value::Real(if b { 1.0 } else { 0.0 })
}
