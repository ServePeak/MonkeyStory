//! Task 13: malformed input is always a typed error, never a panic.

use gmdata::container::{find_header, find_preamble, unshuffle, Error, HEADER_MAGIC, VERSION};
use gmdata::fixtures::executable;
use gmdata::stream::parse;

fn image() -> Option<Vec<u8>> {
    let bytes = std::fs::read(executable()?).ok()?;
    Some(bytes)
}

#[test]
fn truncation_is_reported_at_every_stage() {
    assert!(matches!(find_header(&[]), Err(Error::Truncated(_))));
    assert!(matches!(find_header(&[0u8; 64]), Err(Error::Truncated(_))));
    // A file long enough for the header but with no preamble.
    let mut short = vec![0u8; 0x1E_8480 + 16];
    short[0x1E_8480..0x1E_8484].copy_from_slice(&HEADER_MAGIC.to_le_bytes());
    short[0x1E_8484..0x1E_8488].copy_from_slice(&VERSION.to_le_bytes());
    let header = find_header(&short).expect("header");
    assert!(matches!(
        find_preamble(&short, header),
        Err(Error::NoPreamble)
    ));
}

#[test]
fn a_missing_signature_is_reported_by_name() {
    let bytes = vec![0u8; 0x1E_8480 + 16];
    assert!(matches!(find_header(&bytes), Err(Error::NoHeader(_, _))));
}

#[test]
fn a_key_that_is_not_a_permutation_is_rejected() {
    let bytes = image().expect("fixture present (G1: no vacuous skips)");
    let header = find_header(&bytes).unwrap();
    let mut preamble = find_preamble(&bytes, header).unwrap();
    preamble.key[0] = preamble.key[1];
    let payload = vec![0u8; 32];
    assert!(matches!(unshuffle(&preamble, payload), Err(Error::BadKey)));
}

fn prelude() -> Vec<u8> {
    // filler 0, the 24-byte loader header, one zero-count section, the
    // constants section (it must have entries: a zero-count section and an empty
    // constants header are the same bytes, and the loader treats them as the
    // former), then one section with one record.
    let mut s = Vec::new();
    s.extend_from_slice(&0u32.to_le_bytes());
    s.extend_from_slice(&[0u8; 24]);
    s.extend_from_slice(&0x2BCu32.to_le_bytes());
    s.extend_from_slice(&0u32.to_le_bytes());
    s.extend_from_slice(&0x320u32.to_le_bytes());
    s.extend_from_slice(&1u32.to_le_bytes());
    s.extend_from_slice(&1u32.to_le_bytes());
    s.push(b'k');
    s.extend_from_slice(&1u32.to_le_bytes());
    s.push(b'v');
    s.extend_from_slice(&0x320u32.to_le_bytes());
    s.extend_from_slice(&1u32.to_le_bytes());
    s
}

#[test]
fn a_stream_whose_lengths_exceed_the_data_is_rejected() {
    // One section claiming a record of 0xFFFFFFFF bytes.
    let mut s = prelude();
    s.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    let err = parse(&s).unwrap_err();
    assert!(matches!(err, Error::Length(0xFFFF_FFFF, _)), "{err}");
}

#[test]
fn a_zero_length_record_is_an_error_not_a_silent_skip() {
    let mut s = prelude();
    s.extend_from_slice(&0u32.to_le_bytes());
    assert!(matches!(parse(&s), Err(Error::Length(0, _))));
}

#[test]
fn a_corrupt_zlib_record_is_an_inflate_error() {
    use gmdata::stream::Record;
    let record = Record {
        offset: 0,
        stored: vec![0x78, 0x9c, 0xff, 0xff, 0xff],
    };
    assert!(matches!(record.payload(), Err(Error::Inflate(_))));
    let decoded = record.decode();
    assert!(matches!(decoded, Err(Error::Inflate(_))));
}

#[test]
fn every_truncation_of_the_real_file_that_parses_does_not_panic() {
    // Cut the real file at a spread of points and require a Result, never a
    // panic, from each stage.
    let bytes = image().expect("fixture present (G1: no vacuous skips)");
    for cut in [
        0,
        64,
        0x1E_8480,
        0x1E_8480 + 8,
        0x22_C32B,
        0x22_CE6F,
        bytes.len() / 2,
    ] {
        let piece = &bytes[..cut.min(bytes.len())];
        let _ = find_header(piece);
        if let Ok(header) = find_header(piece) {
            if let Ok(preamble) = find_preamble(piece, header) {
                let data = piece[preamble.payload_offset..].to_vec();
                if let Ok(stream) = unshuffle(&preamble, data) {
                    let _ = parse(&stream);
                }
            }
        }
    }
}
