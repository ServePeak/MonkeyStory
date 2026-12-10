//! E4 pinned: walking a stream must hand out exactly the records `parse`
//! collects, in the same order and with the same header.
//!
//! The loader now decodes records as the walk reaches them instead of building
//! a `Stream` first, so the two paths have to agree byte for byte. Synthetic
//! stream: one constants entry, two sections of two records, then room order.

use gmdata::stream::{parse, walk};

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn record(out: &mut Vec<u8>, name: &[u8], payload: &[u8]) {
    let body = 8 + name.len() + payload.len();
    push_u32(out, body as u32);
    push_u32(out, 0);
    push_u32(out, name.len() as u32);
    out.extend_from_slice(name);
    out.extend_from_slice(payload);
}

fn stream_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, 0); // filler dword count
    push_u32(&mut out, 0); // zero
    push_u32(&mut out, 0x1234); // word
    out.extend_from_slice(&[7u8; 16]); // serial
    push_u32(&mut out, 0x2BC); // constants version
    push_u32(&mut out, 1);
    push_u32(&mut out, 4);
    out.extend_from_slice(b"GAME");
    push_u32(&mut out, 1);
    out.extend_from_slice(b"1");

    for section in 0..2u32 {
        push_u32(&mut out, 0x2C6);
        push_u32(&mut out, 2);
        for slot in 0..2u32 {
            let name = format!("s{section}{slot}");
            record(&mut out, name.as_bytes(), &[slot as u8; 16]);
        }
    }

    // 700 is a version code, so the walk needs a non-version dword before the
    // room-order header to stop the section loop.
    push_u32(&mut out, 0xFFFF_FFFF);
    push_u32(&mut out, 700);
    push_u32(&mut out, 2);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    out
}

#[test]
fn walking_a_stream_matches_parsing_it() {
    let bytes = stream_bytes();
    let stream = parse(&bytes).expect("the synthetic stream parses");

    let mut seen: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    let (header, sections) = walk(&bytes, |index, view| {
        seen.push((index, view.offset, view.stored.to_vec()));
        Ok(())
    })
    .expect("the synthetic stream walks");

    assert_eq!(header.filler, stream.filler);
    assert_eq!(header.word, stream.word);
    assert_eq!(header.serial, stream.serial);
    assert_eq!(header.constants, stream.constants);
    assert_eq!(header.room_order, stream.room_order);
    assert_eq!(sections.len(), stream.sections.len());
    assert_eq!(sections[1].count, stream.sections[1].records.len());
    assert_eq!(sections[1].version, stream.sections[1].version);

    let expected: Vec<(usize, usize, Vec<u8>)> = stream
        .sections
        .iter()
        .enumerate()
        .flat_map(|(index, section)| {
            section
                .records
                .iter()
                .map(move |record| (index, record.offset, record.stored.clone()))
        })
        .collect();
    assert_eq!(seen, expected, "the walk hands out the parse's records");
}

#[test]
fn a_walked_record_decodes_like_the_stored_one() {
    let bytes = stream_bytes();
    let stream = parse(&bytes).expect("parse");
    let mut decoded = Vec::new();
    walk(&bytes, |_, view| {
        decoded.push(view.decode().expect("the record decodes"));
        Ok(())
    })
    .expect("walk");

    let stored: Vec<gmdata::stream::Decoded> = stream
        .sections
        .iter()
        .flat_map(|section| section.records.iter())
        .map(|record| record.decode().expect("the stored record decodes"))
        .collect();
    assert_eq!(decoded, stored, "same names and payloads either way");
}
