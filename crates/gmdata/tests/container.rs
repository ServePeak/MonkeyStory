//! Task 2: the header. Values from `decompile/notes/data-inventory.md`.

use gmdata::container::{find_header, HEADER_MAGIC, HEADER_OFFSET, VERSION};
use gmdata::fixtures::executable;

fn image() -> Option<Vec<u8>> {
    let path = executable()?;
    Some(std::fs::read(path).expect("readable executable"))
}

#[test]
fn the_header_is_where_the_notes_say() {
    let bytes = image().expect("fixture present (G1: no vacuous skips)");
    let header = find_header(&bytes).expect("a header");
    assert_eq!(header.offset, HEADER_OFFSET as u64);
}

#[test]
fn the_header_fields_are_the_ones_the_notes_record() {
    let bytes = image().expect("fixture present (G1: no vacuous skips)");
    let header = find_header(&bytes).expect("a header");
    assert_eq!(header.magic, HEADER_MAGIC);
    assert_eq!(header.version, VERSION);
    assert_eq!(header.reserved, 0, "reserved dword");
    assert_eq!(header.version2, VERSION);
}

#[test]
fn a_header_outside_the_known_window_is_still_found() {
    // An earlier build stores the header below the window; the search must
    // validate the fields, not just hit the magic.
    let mut bytes = vec![0u8; 0x1E_9000 + 32];
    let at = 0x1E_9000;
    bytes[at..at + 4].copy_from_slice(&HEADER_MAGIC.to_le_bytes());
    bytes[at + 4..at + 8].copy_from_slice(&VERSION.to_le_bytes());
    bytes[at + 8..at + 12].copy_from_slice(&0u32.to_le_bytes());
    bytes[at + 12..at + 16].copy_from_slice(&VERSION.to_le_bytes());
    let header = find_header(&bytes).expect("found at the other offset");
    assert_eq!(header.offset, at as u64);
}

#[test]
fn a_file_without_a_header_is_an_error() {
    let bytes = vec![0u8; 0x1E_9000];
    assert!(find_header(&bytes).is_err());
}

#[test]
fn a_truncated_file_is_an_error_not_a_panic() {
    let bytes = vec![0u8; 16];
    let err = find_header(&bytes).unwrap_err();
    assert!(
        matches!(err, gmdata::container::Error::Truncated(_)),
        "{err}"
    );
}
