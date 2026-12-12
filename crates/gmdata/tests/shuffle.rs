//! Task 3: the shuffle. Values from the independent reader
//! (`tools/unshuffle_inventory.py`) and `decompile/notes/data-inventory.md`.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;

fn payload() -> Option<(Vec<u8>, gmdata::container::Preamble)> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    Some((data, preamble))
}

#[test]
fn the_preamble_is_where_the_notes_say() {
    let (_, p) = payload().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(p.payload_offset, 0x22CE6F);
    assert_eq!(p.payload_len, 49_650_613);
    assert_eq!(p.skip_a, 511);
    assert_eq!(p.skip_b, 143);
}

#[test]
fn the_key_is_a_permutation() {
    let (_, p) = payload().expect("fixture present (G1: no vacuous skips)");
    let mut sorted = p.key;
    sorted.sort_unstable();
    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    assert_eq!(sorted, identity);
}

#[test]
fn the_payload_runs_to_the_end_of_the_file() {
    let (data, p) = payload().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(
        p.payload_offset + p.payload_len,
        std::fs::metadata(executable().unwrap()).unwrap().len() as usize
    );
    assert_eq!(data.len(), 49_650_613);
}

#[test]
fn the_shuffle_is_undone_to_the_stream_the_loader_reads() {
    let (data, p) = payload().expect("fixture present (G1: no vacuous skips)");
    let stream = unshuffle(&p, data).expect("a permutation key");
    // The stream's first dword is the filler count: 2,820.
    assert_eq!(u32_at(&stream, 0), 2_820);
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
