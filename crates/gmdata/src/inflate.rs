//! zlib inflate for stored payloads, on the zlib-rs backend.
//!
//! One implementation behind every inflate site (`stream`, `sprite`,
//! and mkboot's tree loader through `gmdata::inflate::decompress`),
//! so the decoder choice is made once and measured once.
//!
//! Evidence (docs/optimization-rejected.md §4, Rank 2): on the VM
//! (Linux x86, throttled) miniz_oxide 0.8 beat flate2 3/3 trials and
//! the swap was rejected there. On Mac Intel (i7-8750H, macOS 15.8.1,
//! contended host, CPU-time isolated) the ranking reversed over the
//! full 2,308-blob corpus (44,360,768 B → 156,397,663 B, all outputs
//! byte-identical to miniz_oxide): medians miniz 191.1/349.2 MB/s vs
//! zlib-rs Inflate direct 221.9/467.2 MB/s across two full-corpus
//! runs. Apple Silicon is unmeasured — the NEON paths may rank
//! differently; retest before claiming AS.
//!
//! Compression stays on miniz_oxide: the deflate sites in this
//! workspace (tree writer, PNG writer, texture blobs) are write-once
//! paths where decode speed is irrelevant, and their bytes are
//! pinned by parity tests. Only inflate moves.

use crate::container::Error;

/// Inflate one zlib stream to a fresh `Vec` — the drop-in for
/// `miniz_oxide::inflate::decompress_to_vec_zlib` at the sites that
/// used it. Fresh decoder + fresh output per call, grown in 32 KiB
/// chunks (flate2's read-buffer default), with no upfront sizing
/// guess: production callers never know the inflated length ahead
/// (the `read_exact` leg that pre-sizes from a prior pass measured
/// faster still, but that shape needs a second decode to size).
pub fn decompress(stored: &[u8]) -> Result<Vec<u8>, Error> {
    let mut inflate = zlib_rs::Inflate::new(true, 15);
    let mut out: Vec<u8> = Vec::new();
    let mut input = stored;
    loop {
        let before_in = inflate.total_in();
        let before_out = inflate.total_out();
        if out.capacity() == out.len() {
            out.reserve(32 * 1024);
        }
        // SAFETY: the spare slice covers exactly [len..capacity] of a
        // live allocation; decompress_uninit writes initialised bytes
        // there, and only [0..produced] is exposed via set_len below.
        // No other reference to the spare slice is live across the set_len.
        let spare: &mut [std::mem::MaybeUninit<u8>] = {
            let len = out.len();
            let cap = out.capacity();
            let ptr = out.as_mut_ptr().cast::<std::mem::MaybeUninit<u8>>();
            // SAFETY: ptr.add(len) is within the allocation and cap-len
            // is exactly the remaining allocation length.
            unsafe { std::slice::from_raw_parts_mut(ptr.add(len), cap - len) }
        };
        let status = inflate
            .decompress_uninit(input, spare, zlib_rs::InflateFlush::NoFlush)
            .map_err(|e| Error::Inflate(format!("zlib-rs: {e:?}")))?;
        let produced = (inflate.total_out() - before_out) as usize;
        let consumed = (inflate.total_in() - before_in) as usize;
        // SAFETY: zlib-rs wrote exactly `produced` initialised bytes into
        // the spare capacity; extending len exposes only those.
        let new_len = out.len() + produced;
        unsafe { out.set_len(new_len) };
        input = &input[consumed..];
        match status {
            zlib_rs::Status::StreamEnd => break,
            zlib_rs::Status::Ok | zlib_rs::Status::BufError => {
                if consumed == 0 && produced == 0 {
                    // No progress: either the input ran out before the
                    // stream ended (truncated/corrupt), or the output
                    // filled exactly and the next iteration reserves
                    // more. The latter is the only no-progress case with
                    // spare capacity left after reserve, so a stall here
                    // is a corrupt stream, not a spinning bug.
                    return Err(Error::Inflate(
                        "zlib-rs: no progress before stream end".to_string(),
                    ));
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_miniz_bytes_and_rejects_garbage() {
        // miniz_oxide writes the fixtures (its deflate stays); the
        // zlib-rs inflate must reproduce them byte for byte. Sizes
        // straddle the 32 KiB growth chunk (32767/32768/32769) and a
        // ~1 MiB incompressible payload, so the reserve-on-full loop
        // and cross-iteration consumed/produced accounting are pinned.
        let mut payloads: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"x".to_vec(),
            b"hello zlib world".repeat(64),
            (0u32..10_000).map(|i| (i % 251) as u8).collect(),
        ];
        for n in [32 * 1024 - 1, 32 * 1024, 32 * 1024 + 1] {
            // Incompressible-ish pattern (LCG) so deflate stores real
            // blocks and inflate must cross chunk boundaries mid-stream.
            let mut state = 0x1234_5678u32 ^ n as u32;
            payloads.push(
                (0..n)
                    .map(|_| {
                        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (state >> 24) as u8
                    })
                    .collect(),
            );
        }
        payloads.push(
            (0..1024 * 1024)
                .map(|i| ((i * 2654435761usize) >> 24) as u8)
                .collect(),
        );
        for payload in &payloads {
            let stored = miniz_oxide::deflate::compress_to_vec_zlib(payload, 9);
            assert_eq!(decompress(&stored).unwrap(), *payload);
            // Trailing garbage after a valid stream is accepted and
            // ignored — parity with miniz_oxide (review N2).
            let mut with_tail = stored.clone();
            with_tail.extend_from_slice(b"trailing junk");
            assert_eq!(decompress(&with_tail).unwrap(), *payload);
        }
        assert!(decompress(b"not a zlib stream at all").is_err());
        assert!(decompress(&[]).is_err());
        let mut truncated = miniz_oxide::deflate::compress_to_vec_zlib(b"payload", 9);
        truncated.truncate(truncated.len() - 3);
        assert!(decompress(&truncated).is_err());
        // Corrupt adler trailer: stream decodes but the check fails.
        let mut bad_adler = miniz_oxide::deflate::compress_to_vec_zlib(b"payload", 9);
        let last = bad_adler.len() - 1;
        bad_adler[last] ^= 0xFF;
        assert!(decompress(&bad_adler).is_err());
        // Corruption deep inside a multi-chunk stream also errors.
        let big: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
        let mut corrupt = miniz_oxide::deflate::compress_to_vec_zlib(&big, 9);
        let mid = corrupt.len() / 2;
        corrupt[mid] ^= 0xFF;
        assert!(decompress(&corrupt).is_err());
    }
}
