//! Tokens. Keyword and operator tables from the runner's lexers.

use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kw {
    If,
    Then,
    Else,
    While,
    Do,
    For,
    With,
    Until,
    Repeat,
    Exit,
    Return,
    Break,
    Continue,
    Switch,
    Case,
    Default,
    Var,
    GlobalVar,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokKind {
    Num(f64),
    Str(String),
    Ident(String),
    Keyword(Kw),
    Op(&'static str),
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tok {
    pub kind: TokKind,
    pub pos: usize,
}

const KEYWORDS: &[(&str, Kw)] = &[
    ("if", Kw::If),
    ("then", Kw::Then),
    ("else", Kw::Else),
    ("while", Kw::While),
    ("do", Kw::Do),
    ("for", Kw::For),
    ("with", Kw::With),
    ("until", Kw::Until),
    ("repeat", Kw::Repeat),
    ("exit", Kw::Exit),
    ("return", Kw::Return),
    ("break", Kw::Break),
    ("continue", Kw::Continue),
    ("switch", Kw::Switch),
    ("case", Kw::Case),
    ("default", Kw::Default),
    ("var", Kw::Var),
    ("globalvar", Kw::GlobalVar),
];

const WORD_OPS: &[(&str, &str)] = &[
    ("and", "&&"),
    ("or", "||"),
    ("not", "!"),
    ("div", "div"),
    ("mod", "mod"),
    // GML's `xor` is a logical operator on truth values; `^` is bitwise.
    ("xor", "xor"),
];

/// Two-character operators, longest match first.
const OPS2: &[&str] = &[
    ":=", "+=", "-=", "*=", "/=", "|=", "&=", "^=", "<<", ">>", "&&", "||", "<=", "==", "!=", "<>",
    ">=",
];
const OPS1: &[&str] = &[
    "=", "(", ")", "[", "]", "{", "}", ";", ":", ",", "<", ">", "+", "-", "*", "/", "!", ".", "|",
    "&", "^", "~",
];

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn skip_space(&mut self) {
        loop {
            while self.pos < self.src.len() && (self.src[self.pos] as char).is_whitespace() {
                self.pos += 1;
            }
            if self.src[self.pos..].starts_with(b"//") {
                while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            if self.src[self.pos..].starts_with(b"/*") {
                self.pos += 2;
                while self.pos < self.src.len() && !self.src[self.pos..].starts_with(b"*/") {
                    self.pos += 1;
                }
                self.pos = (self.pos + 2).min(self.src.len());
                continue;
            }
            break;
        }
    }

    fn number(&mut self) -> Result<f64, Error> {
        let start = self.pos;
        let rest = &self.src[self.pos..];
        if rest.starts_with(b"$") {
            self.pos += 1;
            let s = self.pos;
            while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_hexdigit() {
                self.pos += 1;
            }
            let text = std::str::from_utf8(&self.src[s..self.pos]).unwrap_or("");
            return i64::from_str_radix(text, 16)
                .map(|v| v as f64)
                .map_err(|_| Error::Parse {
                    pos: start,
                    what: "bad hex literal".into(),
                });
        }
        if rest.starts_with(b"0x") || rest.starts_with(b"0X") {
            self.pos += 2;
            let s = self.pos;
            while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_hexdigit() {
                self.pos += 1;
            }
            let text = std::str::from_utf8(&self.src[s..self.pos]).unwrap_or("");
            return i64::from_str_radix(text, 16)
                .map(|v| v as f64)
                .map_err(|_| Error::Parse {
                    pos: start,
                    what: "bad hex literal".into(),
                });
        }
        while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos < self.src.len() && self.src[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < self.src.len() && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E') {
            let save = self.pos;
            self.pos += 1;
            if self.pos < self.src.len()
                && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
            {
                self.pos += 1;
            }
            let digits = self.pos;
            while self.pos < self.src.len() && (self.src[self.pos] as char).is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == digits {
                self.pos = save;
            }
        }
        let text = std::str::from_utf8(&self.src[start..self.pos]).unwrap_or("");
        text.parse::<f64>().map_err(|_| Error::Parse {
            pos: start,
            what: format!("bad number {text}"),
        })
    }

    fn string(&mut self) -> Result<String, Error> {
        let start = self.pos;
        let quote = self.src[self.pos];
        self.pos += 1; // opening quote
        let mut out = Vec::new();
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c == quote {
                self.pos += 1;
                // GM stores strings as bytes; keep the escapes the data uses.
                return Ok(String::from_utf8_lossy(&out).into_owned());
            }
            // FUN_0053f994 copies bytes verbatim up to the closing quote:
            // there is no escape expansion in the runner's string lexer.
            out.push(c);
            self.pos += 1;
        }
        Err(Error::Parse {
            pos: start,
            what: "unterminated string".into(),
        })
    }
}

/// Lex a GML source into tokens, ending with `End`.
pub fn lex(src: &str) -> Result<Vec<Tok>, Error> {
    let mut lx = Lexer {
        src: src.as_bytes(),
        pos: 0,
    };
    let mut out = Vec::new();
    loop {
        lx.skip_space();
        if lx.pos >= lx.src.len() {
            out.push(Tok {
                kind: TokKind::End,
                pos: lx.pos,
            });
            return Ok(out);
        }
        let pos = lx.pos;
        let c = lx.src[pos];
        let rest = &lx.src[pos..];
        if (c as char).is_ascii_digit()
            || c == b'$'
            || (c == b'.' && pos + 1 < lx.src.len() && (lx.src[pos + 1] as char).is_ascii_digit())
        {
            let n = lx.number()?;
            out.push(Tok {
                kind: TokKind::Num(n),
                pos,
            });
            continue;
        }
        if c == b'"' || c == b'\'' {
            // GameMaker accepts a string in single or double quotes, and the
            // game uses both: the Load object's prompt is `get_string('Username:', ...)`.
            let s = lx.string()?;
            out.push(Tok {
                kind: TokKind::Str(s),
                pos,
            });
            continue;
        }
        if c == b'_' || (c as char).is_ascii_alphabetic() {
            while lx.pos < lx.src.len()
                && (lx.src[lx.pos] == b'_' || (lx.src[lx.pos] as char).is_ascii_alphanumeric())
            {
                lx.pos += 1;
            }
            let word = std::str::from_utf8(&lx.src[pos..lx.pos])
                .unwrap_or("")
                .to_string();
            // `true` and `false` are the runner's numeric literals, not
            // identifiers: the game writes `if show_question(...)=true` and
            // `draw_rectangle(..., true)`. Reading them as variables gave both
            // the value 0, so a merchant's Yes answered No and an outlined
            // rectangle was filled.
            if word == "true" {
                out.push(Tok {
                    kind: TokKind::Num(1.0),
                    pos,
                });
                continue;
            }
            if word == "false" {
                out.push(Tok {
                    kind: TokKind::Num(0.0),
                    pos,
                });
                continue;
            }
            if let Some((_, sym)) = WORD_OPS.iter().find(|(w, _)| *w == word) {
                out.push(Tok {
                    kind: TokKind::Op(sym),
                    pos,
                });
            } else if let Some((_, kw)) = KEYWORDS.iter().find(|(k, _)| *k == word) {
                out.push(Tok {
                    kind: TokKind::Keyword(*kw),
                    pos,
                });
            } else {
                out.push(Tok {
                    kind: TokKind::Ident(word),
                    pos,
                });
            }
            continue;
        }
        if let Some(op) = OPS2.iter().find(|o| rest.starts_with(o.as_bytes())) {
            lx.pos += 2;
            out.push(Tok {
                kind: TokKind::Op(op),
                pos,
            });
            continue;
        }
        if let Some(op) = OPS1.iter().find(|o| rest.starts_with(o.as_bytes())) {
            lx.pos += 1;
            out.push(Tok {
                kind: TokKind::Op(op),
                pos,
            });
            continue;
        }
        return Err(Error::Parse {
            pos,
            what: format!("unexpected character {:?}", c as char),
        });
    }
}
