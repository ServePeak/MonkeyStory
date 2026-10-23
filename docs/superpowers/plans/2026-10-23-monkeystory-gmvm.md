# MonkeyStory `gmvm` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a GML interpreter that runs the game's fourteen scripts exactly as the runner's does — same values, same operators, same control flow, same error text.

**Architecture:** one crate, `gmvm`: a `Value` type, a lexer, a parser to an AST, an interpreter over that AST, and a builtin registry behind a host trait. The runner compiles GML to bytecode and interprets that; this port keeps the same *semantics* and interprets the source instead, because the source ships in the data and the semantics are what parity means (spec §"GML is interpreted as text").

**Tech Stack:** Rust 2021, `thiserror`. No other dependencies, no `unsafe`.

**Spec:** `docs/superpowers/specs/2026-10-23-monkeystory-1to1-rust-port-design.md`.
**Evidence:** `decompile/notes/subsystem-gml.md` — value model, dispatch, signals, operators, variable scoping and the builtin registry, each with addresses. `tools/gml_surface.py` knows the syntactic surface the game's own code uses.
**Depends on:** `gmdata` (the scripts).

## Global Constraints

- Semantics come from the runner, not from what GML "usually means". Where the note and the code disagree, the code wins and the note is corrected in the same commit.
- Truth is `value >= 0.5` for reals; anything else is an error, not a coercion. The constant is `0.5f` at VA 0x528014.
- Comparisons yield `1.0` or `0.0`. `+` concatenates strings; every other operator on a string is the type error.
- Error text is verbatim: `Expression expected`, `Array index >= 32000`, `Negative array index`, `Wrong type of arguments to +/*/div/mod/&&/||/etc.`.
- No panics on malformed GML: parse and runtime errors are typed, with the source position when known.
- Determinism: the same program and inputs produce the same result and the same error.

## File Structure

| File | Responsibility |
| --- | --- |
| `crates/gmvm/src/value.rs` | `Value`, truth, arithmetic, comparison, conversion |
| `crates/gmvm/src/lexer.rs` | tokens, keywords, operators, comments, literals |
| `crates/gmvm/src/ast.rs` | expressions and statements |
| `crates/gmvm/src/parser.rs` | precedence climbing, statements, calls, arrays, accessors |
| `crates/gmvm/src/interp.rs` | statement and expression evaluation, control signals |
| `crates/gmvm/src/scope.rs` | self/other/globals/locals/instance-variable resolution |
| `crates/gmvm/src/host.rs` | the `Host` trait and the builtin registry |
| `crates/gmvm/src/error.rs` | typed errors carrying the runner's messages |

## Task 1: Value semantics

**Files:** create the crate, `value.rs`, `error.rs`; test `tests/value.rs`.

**Interfaces:** `Value { Real(f64), Str(Rc<str>) }`, `Value::truth(&self) -> Result<bool, Error>`, `Value::add/sub/mul/div/modulo/…`, `Value::compare(&self, other) -> Result<std::cmp::Ordering, Error>`.

- [ ] **Step 1: Write the failing tests** — `truth(Real(0.5)) == true`, `truth(Real(0.4999)) == false`, `truth(Real(-1.0)) == false`, `truth(Str("x"))` is an `Error::Type`; `Real(1)+Real(2) == Real(3)`; `Str("a")+Str("b") == Str("ab")`; `Real(1)+Str("b")` is a type error; `Real(2)/Real(4) == 0.5`; `Real(3) div Real(2) == 1`; `Real(-3) mod Real(2) == -1`; `compare(Real(1), Real(1.0)) == Equal`; `compare(Str("a"), Str("b")) == Less`; `compare(Real(1), Str("b"))` is a type error.
- [ ] **Step 2: Run** — expect a compile error: no crate.
- [ ] **Step 3: Implement** the value model. `div` truncates toward zero and `mod` keeps the dividend's sign, which is what the x87 idiv path in `FUN_005265a4` does.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmvm: value semantics`.

## Task 2: Lexer

**Files:** `lexer.rs`; test `tests/lexer.rs`.

**Interfaces:** `Tok { kind: TokKind, text: String, pos: usize }`, `lex(&str) -> Result<Vec<Tok>, Error>`.

- [ ] **Step 1: Write the failing tests** — keywords from the note's table all lex as keywords (`if, then, else, while, do, for, with, until, repeat, exit, return, break, continue, switch, case, default, var, globalvar, and, or, not, div, mod, xor`); two-char operators (`:= += -= *= /= && || <= == != <> >= |= &= ^= << >>`) are single tokens; one-char operators and punctuation likewise; `// comment` and `/* comment */` are skipped; `1.5e3`, `0x1F`, `$FF` numeral forms the game uses are numbers; `"a\"b"` is the string `a"b`; a stray `@` is `Error::Unexpected(char, pos)`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** the lexer, longest-match for operators.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmvm: lexer`.

## Task 3: Parser

**Files:** `ast.rs`, `parser.rs`; test `tests/parser.rs`.

**Interfaces:** `Expr::{Num, Str, Var{name, scope, index}, Unary, Binary, Call, Subscript}`, `Stmt::{Block, If, While, DoUntil, For, Repeat, Switch, With, Var, GlobalVar, Assign, Call, Exit, Return, Break, Continue}`; `parse(&str) -> Result<Vec<Stmt>, Error>`.

- [ ] **Step 1: Write the failing tests** — precedence: `1+2*3` is `1+(2*3)`; `1<2 && 2<3` groups comparisons before `&&`; `a = b = c` is right-associative assignment; `-x^2` matches the runner's precedence (assigned in the AST as `-(x^2)` if the note says so); `if a then b else c` at statement level; `do { } until x`; `for (i = 0; i < 10; i += 1) { }`; `switch (x) { case 1: break; default: break; }`; `with (Monkey) { x += 1 }`; `var a, b;` and `globalvar g;`; `a[3] = 1` and `a[3, 4]`; `self.x` and `other.x`; calls with zero to many arguments; an unclosed block is a typed error with a position.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** the parser.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmvm: parser and AST`.

## Task 4: The game's own GML parses

**Files:** test `tests/surface.rs` (uses `gmdata` and the fixture helper).

- [ ] **Step 1: Write the failing test** — every one of the 14 scripts parses, and the parsed form round-trips a stable summary (statement counts) on two runs.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Fix** whatever the game's code uses that the parser lacks; each gap gets a lexer or parser test of its own first.
- [ ] **Step 4: Run** — expect PASS. This is the surface check: the game is the specification.
- [ ] **Step 5: Commit** — `gmvm: the game's GML parses`.

## Task 5: Scope and variables

**Files:** `scope.rs`; test `tests/scope.rs`.

**Interfaces:** `Scope { globals: BTreeMap<String, Value>, locals: Vec<BTreeMap<String, Value>> }`, `Scope::get/set(&mut self, name, idx: Option<(u32,u32)>, who: Who, host: &mut dyn Host)`; `Who::{Self_, Other}`.

- [ ] **Step 1: Write the failing tests** — a `var` shadows a builtin for the rest of its block and is gone after; a `globalvar` writes the global; an unset user variable reads as `0` and is created on write (`FUN_004a8a30`'s default through `PTR_DAT_0058faa0`); array index ≥ 32000 is `Array index >= 32000`; a negative index is `Negative array index`; the 2D encoding is `row * 32000 + col`.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmvm: scopes and variables`.

## Task 6: Interpreter and control signals

**Files:** `interp.rs`; test `tests/interp.rs` with an in-memory `Host`.

- [ ] **Step 1: Write the failing tests** — `while` stops on a condition < 0.5; `do…until` runs once first; `for` runs its init once; `repeat n` runs n times; `break` leaves the innermost loop and `continue` skips to the next iteration; `exit` ends the program; `return v` sets the script's value; `switch` falls through case bodies until `break`, `default` runs when nothing matches, and a string case compares by value; `with` runs the body once per matching instance with `self` bound and `other` preserved; an `if` whose condition is a string is `Expression expected`.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** the six signals (`0`, `−2` exit, `−3` break, `−4` continue, `−1` error). **Step 4: Run.** **Step 5: Commit** — `gmvm: interpreter`.

## Task 7: The builtin registry

**Files:** `host.rs`; test `tests/builtins.rs`.

**Interfaces:** `trait Host { fn call(&mut self, self_: i32, other: i32, name: &str, args: &[Value]) -> Result<Value, Error>; fn exists(&self, name: &str) -> bool; }`; `host::registry() -> &'static [BuiltinName]` (name + minimum arity + pro flag), transcribed from the runner's table.

- [ ] **Step 1: Write the failing tests** — the registry holds 1,252 names; `abs`, `string_length`, `sound_loop`, `keyboard_check`, `show_message` are present; a call with fewer arguments than the minimum is a typed error; a Pro-only builtin is refused with `This function is only available in the Pro Edition.`; dispatch order is builtin, then script (id ≥ 100000), then library (≥ 500000).
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** — the registry is data, the dispatch is code, and the host is the seam. **Step 4: Run.** **Step 5: Commit** — `gmvm: builtin registry and dispatch`.

## Task 8: Scripts as callable code

**Files:** extend `interp.rs`; test `tests/scripts.rs`.

- [ ] **Step 1: Write the failing tests** — a script calls another script; recursion terminates with the right value; arguments are positional and missing ones are `0` (the runner zeroes the rest of the 16-slot buffer); a script's `return` reaches the caller; `get_nth` from the game returns what its body says for a two-element call.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmvm: script calls`.

## Task 9: The game's scripts run

**Files:** test `tests/game_scripts.rs`.

- [ ] **Step 1: Write the failing test** — run `get_nth` (the simplest: it indexes a list) and `mpbar`/`expbar` with a recording host that answers the builtins they call; assert the values the bodies produce, and that the host was asked for exactly the builtins the script names.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Fix** semantics the real code exposes. **Step 4: Run.** **Step 5: Commit** — `gmvm: the game's scripts run`.

## Review Focus

- Truth is `>= 0.5`, not `!= 0`: a condition of `0.1` takes the else branch. Pinned in Task 1 and Task 6.
- `div` truncates toward zero and `mod` keeps the dividend's sign; `-3 mod 2` is `-1`. Pinned in Task 1.
- Comparisons produce reals, so `1 && 1` is `1` and `if` can test it. Pinned in Task 2 of the value tests.
- A variable that was never written reads `0` rather than erroring, because the runner sets a default-read flag. Pinned in Task 5.
- String cases in `switch` compare by value (`strcmp`), not by identity. Pinned in Task 6.
