// Differential: Rust unshuffle vs the twin's, same input.
#[test]
fn dump_rust_payload() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = gmdata::container::find_header(&bytes).unwrap();
    let preamble = gmdata::container::find_preamble(&bytes, header).unwrap();
    let payload = bytes[preamble.payload_offset..].to_vec();
    let decoded = gmdata::container::unshuffle(&preamble, payload).unwrap();
    std::fs::write("/tmp/rust_payload.bin", &decoded).unwrap();
    println!(
        "rust payload: {} bytes, first dword {:02x?}",
        decoded.len(),
        &decoded[0..4]
    );
}
