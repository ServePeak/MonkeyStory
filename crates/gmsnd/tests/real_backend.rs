//! Task 6: the real backend, when the machine has an audio device.
#![cfg(feature = "real")]

use gmsnd::backend::Backend;
use gmsnd::backend_rodio::RodioBackend;

#[test]
fn a_real_backend_plays_a_wav_effect_to_its_end() {
    let Some(mut backend) = RodioBackend::new() else {
        eprintln!("skipped: no audio output device on this machine");
        return;
    };
    // A short 16-bit mono WAV at 8 kHz: 0.1 s of silence.
    let rate = 8000u32;
    let samples = rate / 10;
    let data_len = samples * 2;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&vec![0u8; data_len as usize]);

    backend.play_effect("beep", &wav, false);
    assert!(backend.is_playing("beep"), "it started");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!backend.is_playing("beep"), "and it finished");
    backend.play_effect("beep", &wav, false);
    backend.stop_all();
    assert!(!backend.is_playing("beep"));
}
