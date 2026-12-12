//! Task 2: the lexer. Keyword and operator tables from the note (FUN_0053fa60,
//! FUN_005400d0, FUN_00540504).

use gmvm::lexer::{lex, TokKind};

fn kinds(src: &str) -> Vec<TokKind> {
    lex(src)
        .expect("lexes")
        .into_iter()
        .map(|t| t.kind)
        .filter(|k| *k != TokKind::End)
        .collect()
}

#[test]
fn the_keyword_table_is_complete() {
    let src = "if then else while do for with until repeat exit return break continue switch case default var globalvar and or not div mod xor";
    // 18 statement keywords plus the six word operators, which the runner
    // tokenises through the same keyword table and which this lexer emits as
    // the symbol operators they mean.
    let all = kinds(src);
    assert_eq!(all.len(), 24);
    let keywords = all
        .iter()
        .filter(|k| matches!(k, TokKind::Keyword(_)))
        .count();
    let word_ops = all.iter().filter(|k| matches!(k, TokKind::Op(_))).count();
    assert_eq!((keywords, word_ops), (18, 6), "{all:?}");
}

/// `xor` and `^` mean different things in GML (logical vs bitwise); they
/// must not collapse onto one operator token.
#[test]
fn word_xor_and_caret_are_distinct_operators() {
    assert_ne!(kinds("xor")[0], kinds("^")[0]);
    assert_eq!(kinds("xor")[0], TokKind::Op("xor".into()));
    assert_eq!(kinds("^")[0], TokKind::Op("^".into()));
}

#[test]
fn two_char_operators_are_single_tokens() {
    for op in [
        ":=", "+=", "-=", "*=", "/=", "|=", "&=", "^=", "<<", ">>", "&&", "||", "<=", "==", "!=",
        "<>", ">=",
    ] {
        let toks = kinds(op);
        assert_eq!(toks.len(), 1, "{op} lexed as {toks:?}");
        assert!(matches!(toks[0], TokKind::Op(_)));
    }
}

#[test]
fn one_char_operators_and_punctuation() {
    for op in [
        "=", "(", ")", "[", "]", ";", ":", ",", "<", ">", "+", "-", "*", "/", "!", ".", "|", "&",
        "^", "~",
    ] {
        assert_eq!(kinds(op).len(), 1, "{op}");
    }
}

#[test]
fn comments_and_whitespace_disappear() {
    let toks = kinds("a // line\n b /* block\n comment */ c");
    assert_eq!(toks.len(), 3);
    assert_eq!(toks[0], TokKind::Ident("a".into()));
    assert_eq!(toks[1], TokKind::Ident("b".into()));
    assert_eq!(toks[2], TokKind::Ident("c".into()));
}

#[test]
fn numbers_take_the_forms_the_game_uses() {
    assert_eq!(kinds("1.5"), vec![TokKind::Num(1.5)]);
    assert_eq!(kinds("1.5e3"), vec![TokKind::Num(1500.0)]);
    assert_eq!(kinds("0x1F"), vec![TokKind::Num(31.0)]);
    assert_eq!(kinds("$FF"), vec![TokKind::Num(255.0)]);
    assert_eq!(kinds(".5"), vec![TokKind::Num(0.5)]);
    assert_eq!(kinds("100"), vec![TokKind::Num(100.0)]);
}

/// The game confirms merchant sales with `show_question(...)=true` and asks
/// for an outline with `draw_rectangle(..., true)`. Both words are numeric
/// literals in the runner; leaving them as identifiers makes every Yes read 0.
#[test]
fn true_and_false_are_the_numeric_literals_one_and_zero() {
    assert_eq!(kinds("true"), vec![TokKind::Num(1.0)]);
    assert_eq!(kinds("false"), vec![TokKind::Num(0.0)]);
    assert_eq!(
        kinds("a=true"),
        vec![
            TokKind::Ident("a".into()),
            TokKind::Op("="),
            TokKind::Num(1.0)
        ]
    );
}

#[test]
fn strings_keep_their_bytes_verbatim() {
    // The runner's lexer (FUN_0053f994) appends raw bytes; "\\n" is a
    // backslash and an n, not a newline.
    assert_eq!(kinds(r#""x\ny""#), vec![TokKind::Str("x\\ny".into())]);
    assert_eq!(kinds(r#""a\#b""#), vec![TokKind::Str("a\\#b".into())]);
}

#[test]
fn a_stray_character_is_a_typed_error_with_a_position() {
    let err = lex("a @ b").unwrap_err();
    assert!(format!("{err}").contains("parse error at 2"), "{err}");
}

#[test]
fn identifiers_allow_underscores_and_letters() {
    assert_eq!(
        kinds("_a1 b_c"),
        vec![TokKind::Ident("_a1".into()), TokKind::Ident("b_c".into())]
    );
    // A keyword prefix is not a keyword: `iffy` is an identifier.
    assert_eq!(kinds("iffy"), vec![TokKind::Ident("iffy".into())]);
}
