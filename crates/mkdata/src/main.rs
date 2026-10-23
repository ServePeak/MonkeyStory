//! Print the game data inventory.
//!
//! Usage: mkdata <path-to-game.exe>
//!
//! Its counts are compared against `tools/unshuffle_inventory.py`, an
//! independent reader, in the gmdata test suite.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::inventory;
use gmdata::stream::parse;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: mkdata <game.exe>");
        return ExitCode::from(2);
    };
    match run(&path) {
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

fn run(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse(&unshuffle(&preamble, payload)?)?;
    let inv = inventory::build(&stream)?;
    Ok(inventory::render(&inv))
}
