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
pub enum Value {
    Real(f64),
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

    /// `/`: the real quotient.
    pub fn div_real(&self, other: &Value) -> Result<Value, Error> {
        let (a, b) = self.both_real(other)?;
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

    pub fn less(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o == std::cmp::Ordering::Less))
    }

    pub fn less_eq(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o != std::cmp::Ordering::Greater))
    }

    pub fn greater(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o == std::cmp::Ordering::Greater))
    }

    pub fn greater_eq(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o != std::cmp::Ordering::Less))
    }

    pub fn equal(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o == std::cmp::Ordering::Equal))
    }

    pub fn not_equal(&self, other: &Value) -> Result<Value, Error> {
        self.compare(other).map(|o| bool_value(o != std::cmp::Ordering::Equal))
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
