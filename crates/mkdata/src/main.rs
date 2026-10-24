//! The game data's command line: the inventory, the game's own code, and the
//! functions that code calls.
//!
//! Usage:
//!   mkdata <game.exe>            the inventory (counts per resource kind)
//!   mkdata <game.exe> --gml      every code body: scripts, object events,
//!                                room creation code
//!   mkdata <game.exe> --calls    each identifier the code calls, with a count
//!                                and one example site, as TSV
//!   mkdata <game.exe> --actions  each drag-and-drop action the object events
//!                                use, with a count and one example site, as TSV
//!   mkdata <game.exe> --keys     the key codes the keyboard events bind, with
//!                                how many instances bind each, as TSV
//!   mkdata <game.exe> --room-order
//!                                the room order (magic 700) the runner's
//!                                room_goto_next / room_first walk, with names
//!   mkdata <game.exe> --action-params [name]
//!                                every use of an action (all of them when no
//!                                name is given) with its parameters, one per
//!                                line, for reading a behaviour off the data
//!
//! The inventory's counts are compared against `tools/unshuffle_inventory.py`,
//! an independent reader, in the gmdata test suite. `--calls` is what the
//! parity audit (`tools/builtin_audit.py`) joins against the runner's builtin
//! table and against the port's registry.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::inventory;
use gmdata::stream::parse;
use std::collections::BTreeMap;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: mkdata <game.exe> [--gml|--calls]");
        return ExitCode::from(2);
    };
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("--inventory");
    let result = match mode {
        "--inventory" => inventory_of(path),
        "--gml" => code_bodies(path).map(|bodies| render_bodies(&bodies)),
        "--calls" => code_bodies(path).map(|bodies| render_calls(&calls(&bodies))),
        "--actions" => action_sites(path),
        "--action-params" => action_params(path, args.get(2).map(|s| s.as_str())),
        "--room-order" => room_order(path),
        "--keys" => key_bindings(path),
        other => Err(format!("unknown mode {other}").into()),
    };
    match result {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("mkdata: {e}");
            ExitCode::FAILURE
        }
    }
}

fn inventory_of(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse(&unshuffle(&preamble, payload)?)?;
    let inv = inventory::build(&stream)?;
    Ok(inventory::render(&inv))
}

/// The key codes the keyboard families bind: 5 (Keyboard, a held key), 9 (Key
/// Press) and 10 (Key Release). The sub-event is the key code, so this is the
/// input map the front end has to forward.
fn key_bindings(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    let (game, _stream) = mkboot::load(std::path::Path::new(path))?;
    let mut counts: BTreeMap<(u32, i32), usize> = BTreeMap::new();
    for o in game.objects.iter().flatten() {
        for e in &o.events {
            if matches!(e.group, 5 | 9 | 10) {
                *counts.entry((e.group, e.kind)).or_insert(0) += 1;
            }
        }
    }
    let mut out = String::new();
    for ((group, kind), count) in counts {
        let family = match group {
            5 => "Keyboard",
            9 => "KeyPress",
            _ => "KeyRelease",
        };
        out.push_str(&format!("{family}\t{kind}\t{count}\n"));
    }
    Ok(out)
}

/// The room order: the sequence `room_first`, `room_last`, `room_goto_next`,
/// `room_goto_previous` and the DnD actions that move between rooms walk. It is
/// not the room table's index order in this game, so the port must read it.
fn room_order(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    let (game, _stream) = mkboot::load(std::path::Path::new(path))?;
    let mut out = String::new();
    for (position, index) in game.room_order.iter().enumerate() {
        let name = game
            .rooms
            .get(*index as usize)
            .and_then(|r| r.as_ref())
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "(gap)".to_string());
        out.push_str(&format!("{position}\t{index}\t{name}\n"));
    }
    Ok(out)
}

/// Every use of `name` (or of every action when `name` is `None`), with the
/// parameters the record carries: the int parameters in order, then the text
/// parameters, then the flags the runner reads.
fn action_params(path: &str, name: Option<&str>) -> Result<String, Box<dyn std::error::Error>> {
    let (game, _stream) = mkboot::load(std::path::Path::new(path))?;
    let mut out = String::new();
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                if name.map(|n| n == a.name).unwrap_or(true) {
                    let ints: Vec<String> = a.int_params.iter().map(|v| v.to_string()).collect();
                    out.push_str(&format!(
                        "{} | object {} ({}) {}/{} | int[{}] str{:?} rel={} f04={} f08={} f0c={} b={}{}{}\n",
                        a.name, i, o.name, e.group, e.kind, ints.join(","), a.str_params, a.relative,
                        a.f04, a.f08, a.f0c, a.bool16 as u8, a.bool20 as u8, a.bool24 as u8,
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// Every drag-and-drop action the object events use: the game's behaviour lives
/// here, not in code strings. Name, uses, one example site, as TSV.
fn action_sites(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    let (game, _stream) = mkboot::load(std::path::Path::new(path))?;
    let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                let entry = found
                    .entry(a.name.clone())
                    .or_insert((0, format!("object {i} ({}) {}/{}", o.name, e.group, e.kind)));
                entry.0 += 1;
            }
        }
    }
    let mut out = String::new();
    for (name, (count, site)) in &found {
        out.push_str(&format!("{name}\t{count}\t{site}\n"));
    }
    Ok(out)
}

/// One piece of the game's own code, with the resource it belongs to.
struct Body {
    site: String,
    text: String,
}

/// Every code body the game carries: the scripts, the code actions inside every
/// object event, and each room's creation code.
fn code_bodies(path: &str) -> Result<Vec<Body>, Box<dyn std::error::Error>> {
    let (game, _stream) = mkboot::load(std::path::Path::new(path))?;
    let mut bodies = Vec::new();
    for (i, s) in game.scripts.iter().enumerate() {
        if let Some(s) = s {
            bodies.push(Body { site: format!("script {i} ({})", s.name), text: s.source.clone() });
        }
    }
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                if !a.code.is_empty() {
                    bodies.push(Body {
                        site: format!("object {i} ({}) {}/{} {}", o.name, e.group, e.kind, a.name),
                        text: a.code.clone(),
                    });
                }
            }
        }
    }
    for (i, r) in game.rooms.iter().enumerate() {
        if let Some(r) = r {
            if !r.creation_code.is_empty() {
                bodies.push(Body { site: format!("room {i} ({}) creation", r.name), text: r.creation_code.clone() });
            }
        }
    }
    Ok(bodies)
}

fn render_bodies(bodies: &[Body]) -> String {
    let mut out = String::new();
    for b in bodies {
        out.push_str(&format!("===== {}\n{}\n", b.site, b.text));
    }
    out
}

/// A call site: which identifier, and the first place it appears.
fn calls(bodies: &[Body]) -> BTreeMap<String, (usize, String)> {
    let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for body in bodies {
        for word in called_identifiers(&body.text) {
            let entry = found.entry(word).or_insert((0, body.site.clone()));
            entry.0 += 1;
        }
    }
    found
}

fn render_calls(found: &BTreeMap<String, (usize, String)>) -> String {
    let mut out = String::new();
    for (name, (count, site)) in found {
        out.push_str(&format!("{name}\t{count}\t{site}\n"));
    }
    out
}

/// The identifiers a piece of GML calls, that is every word followed by `(`,
/// with strings and comments blanked so their contents are not read as code.
fn called_identifiers(source: &str) -> Vec<String> {
    let text = blank_strings_and_comments(source);
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '(' {
                out.push(word);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// GML with string literals and `//` comments replaced by spaces, keeping the
/// line structure so a site stays readable.
fn blank_strings_and_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(' ');
                for d in chars.by_ref() {
                    if d == '"' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for d in chars.by_ref() {
                    if d == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}
