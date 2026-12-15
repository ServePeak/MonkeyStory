//! Typed errors carrying the runner's own messages.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("Wrong type of arguments to +/*/div/mod/&&/||/etc.")]
    Type,
    #[error("Expression expected")]
    ExpressionExpected,
    #[error("Array index >= 32000")]
    ArrayIndexLarge,
    #[error("Negative array index")]
    ArrayIndexNegative,
    #[error("{0}")]
    Message(&'static str),
    #[error("parse error at {pos}: {what}")]
    Parse { pos: usize, what: String },
    #[error("division by zero")]
    DivisionByZero,
    /// Control-flow signal, not a failure: a host that cannot answer a
    /// dialog synchronously (web/mobile) raised it from `ask` to abort the
    /// current statement. The runtime stores the statement and re-runs it
    /// once the player answers. Propagates like an error; callers that do
    /// not defer dialogs must treat it as "no answer yet", never as a
    /// script fault.
    #[error("dialog pending")]
    DialogPending,
}
