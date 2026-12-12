//! `--debug` overlay: live numbers on the presented buffer plus a stderr
//! line every 500 ms, so a GPU-spike report can be answered with data
//! instead of guesses.
//!
//! What it measures, and what it cannot:
//!
//! * **Sim rate vs present rate.** The game steps at the room's speed
//!   (30 Hz); the window only needs that many presents. If the present
//!   rate reads 60/120 while the sim reads 30, the display link is
//!   re-uploading unchanged frames — on a Mac that is the first suspect
//!   for "GPU spikes" and the paused-MTView path exists to kill it. The
//!   counter increments at every `update_with_buffer` in the main loop,
//!   so a number above the sim rate is a redundant present, measured.
//! * **Frametime** (ms, mean/p95) over the loop iteration, which at 30 Hz
//!   includes the pacing sleep — the busy part is reported separately as
//!   *work* (the frame computation itself) so the two are not confused.
//! * **CPU%** of this process from `getrusage` user+sys deltas (present on
//!   macOS and Linux), and **RSS** from `ru_maxrss` (peak) — both honest
//!   process numbers, no framework.
//! * **Phase breakdown** from `gmrt::timing` atomics (deltas since the
//!   last report), which needs `MONKEYSTORY_FRAME_TIMING=1` to have any
//!   marks; `--debug` sets that up for itself (see `main`).
//! * **GPU busy%** on macOS via IOKit `IOAccelerator` performance
//!   statistics (`Device Utilization %`). This is the *device-wide* busy
//!   fraction the driver reports, not this process's share — there is no
//!   public per-process GPU accounting on macOS. It is shown because a
//!   spike that coincides with a 60 Hz present rate (and not with CPU
//!   work) is still diagnostic. On machines where the statistic is
//!   absent it reads `n/a`, never a invented number. Wattage and
//!   temperature are *not* available to an unprivileged process on macOS
//!   (they need root/`sudo powermetrics`); the file points at the system
//!   tools instead of guessing.
//!
//! The overlay draws into a *copy* of the presented buffer after the
//! present, for display only; the sim's canvas and buffer are never
//! touched, so `--debug` cannot change game behaviour. When the flag is
//! off, not one instruction of this module runs.

use std::time::{Duration, Instant};

/// A 3x5 bitmap font: enough for digits, `.:-%/msµs` and the uppercase
/// letters the labels use. Each glyph is five rows of three bits.
mod font {
    pub fn glyph(c: char) -> Option<[u8; 5]> {
        Some(match c {
            '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
            '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
            '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
            '3' => [0b111, 0b001, 0b011, 0b001, 0b111],
            '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
            '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
            '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
            '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
            '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
            '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
            '.' => [0, 0, 0, 0, 0b010],
            ':' => [0, 0b010, 0, 0b010, 0],
            '-' => [0, 0, 0b111, 0, 0],
            '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
            '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
            ' ' => [0, 0, 0, 0, 0],
            '?' => [0b010, 0b101, 0b001, 0, 0b010],
            'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
            'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
            'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
            'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
            'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
            'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
            'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
            'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
            'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
            'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
            'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
            'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
            'N' => [0b101, 0b111, 0b111, 0b101, 0b101],
            'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
            'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
            'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
            'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
            'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
            'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
            'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
            'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
            'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
            _ => return None,
        })
    }
}

/// Draw one line of the overlay into a 0RGB `u32` buffer (the format
/// `present_buffer` produces), top-left at (`x`, `y`), 1 px per font bit,
/// clipped to the buffer. Characters without a glyph render as `?`-ish
/// blanks — the labels only use the glyph set above.
pub fn draw_text(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    text: &str,
    colour: u32,
) {
    let mut cx = x;
    for ch in text.chars() {
        if let Some(g) = font::glyph(ch.to_ascii_uppercase()) {
            for (row, bits) in g.iter().enumerate() {
                let yy = y + row;
                if yy >= height {
                    break;
                }
                for col in 0..3usize {
                    if bits & (0b100 >> col) != 0 {
                        let xx = cx + col;
                        if xx < width {
                            buffer[yy * width + xx] = colour;
                        }
                    }
                }
            }
        }
        cx += 4;
        if cx >= width {
            break;
        }
    }
}

/// Process CPU time (user + sys, seconds) and peak RSS (bytes) from
/// `getrusage(RUSAGE_SELF)`. macOS reports `ru_maxrss` in bytes; Linux in
/// KiB — the cfg handles both. `None` if the call fails, which is the
/// honest answer rather than a made-up number.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn rusage_cpu_rss() -> Option<(f64, u64)> {
    #[repr(C)]
    struct Timeval {
        tv_sec: i64,
        tv_usec: i64,
    }
    #[repr(C)]
    struct Rusage {
        ru_utime: Timeval,
        ru_stime: Timeval,
        ru_maxrss: i64,
        // The rest of `struct rusage` is only read through these fields;
        // the kernel writes the whole struct, so reserve the tail.
        _tail: [u8; 200],
    }
    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    const RUSAGE_SELF: i32 = 0;
    let mut usage = Rusage {
        ru_utime: Timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
        ru_stime: Timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
        ru_maxrss: 0,
        _tail: [0; 200],
    };
    if unsafe { getrusage(RUSAGE_SELF, &mut usage) } != 0 {
        return None;
    }
    let cpu = usage.ru_utime.tv_sec as f64
        + usage.ru_utime.tv_usec as f64 / 1e6
        + usage.ru_stime.tv_sec as f64
        + usage.ru_stime.tv_usec as f64 / 1e6;
    let rss = if cfg!(target_os = "macos") {
        usage.ru_maxrss.max(0) as u64
    } else {
        (usage.ru_maxrss.max(0) as u64) * 1024
    };
    Some((cpu, rss))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn rusage_cpu_rss() -> Option<(f64, u64)> {
    None
}

/// Device-wide GPU busy fraction (0.0–1.0) on macOS, via IOKit
/// `IOAccelerator` performance statistics. This is the driver's
/// device-busy number, **not** this process's share — macOS exposes no
/// public per-process GPU accounting. `None` where the statistic is
/// absent (older GPUs/VMs), which the HUD prints as `n/a`.
#[cfg(target_os = "macos")]
fn gpu_busy_fraction() -> Option<f64> {
    use std::ffi::{c_char, c_void};

    const K_IO_ACCELERATOR_CLASS_NAME: &[u8] = b"IOAccelerator\0";
    // Link by framework, not `-lIOKit`: there is no libIOKit.dylib to
    // find — IOKit ships as IOKit.framework. (`#[link(name = "IOKit")]`
    // passes `-lIOKit` and the link fails with "library 'IOKit' not
    // found"; `#[link(name = "IOKit", kind = "framework")]` passes
    // `-framework IOKit`, which is what the macOS linker understands.)
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOServiceMatching(name: *const c_char) -> *mut c_void;
        fn IOServiceGetMatchingServices(
            master: *mut c_void,
            matching: *mut c_void,
            iter: *mut u32,
        ) -> i32;
        fn IOIteratorNext(iter: u32) -> u32;
        fn IOObjectRelease(obj: u32) -> i32;
        fn IORegistryEntryCreateCFProperty(
            entry: u32,
            key: *const c_void,
            allocator: *const c_void,
            options: u32,
        ) -> *mut c_void;
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            cstr: *const c_char,
            encoding: u32,
        ) -> *mut c_void;
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFNumberGetValue(num: *const c_void, ty: i64, out: *mut c_void) -> bool;
        fn CFRelease(cf: *const c_void);
    }
    const KCF_NULLING: *const c_void = std::ptr::null();
    unsafe {
        let matching = IOServiceMatching(K_IO_ACCELERATOR_CLASS_NAME.as_ptr() as *const c_char);
        if matching.is_null() {
            return None;
        }
        let mut iter: u32 = 0;
        if IOServiceGetMatchingServices(std::ptr::null_mut(), matching, &mut iter) != 0 {
            return None;
        }
        let mut busy: Option<f64> = None;
        loop {
            let service = IOIteratorNext(iter);
            if service == 0 {
                break;
            }
            // `PerformanceStatistics` dict on the accelerator.
            let key = CFStringCreateWithCString(
                KCF_NULLING,
                b"PerformanceStatistics\0".as_ptr() as *const c_char,
                0x0800_0100, // CFStringEncodingUTF8
            );
            if !key.is_null() {
                let dict = IORegistryEntryCreateCFProperty(service, key, KCF_NULLING, 0);
                CFRelease(key);
                if !dict.is_null() {
                    // "Device Utilization %" is the driver-reported busy
                    // fraction (0–100).
                    let busy_key = CFStringCreateWithCString(
                        KCF_NULLING,
                        b"Device Utilization %\0".as_ptr() as *const c_char,
                        0x0800_0100,
                    );
                    if !busy_key.is_null() {
                        let value = CFDictionaryGetValue(dict, busy_key);
                        if !value.is_null() {
                            // "Device Utilization %" is an integer percent
                            // (kCFNumberSInt64Type = 4, kCFNumberNSIntegerType
                            // = 15 on 64-bit). Reading it as Float64 bit-
                            // patterns would be garbage, so read an i64.
                            let mut pct: i64 = 0;
                            if CFNumberGetValue(value, 4, &mut pct as *mut i64 as *mut c_void)
                                || CFNumberGetValue(value, 15, &mut pct as *mut i64 as *mut c_void)
                            {
                                busy = Some(((pct as f64) / 100.0).clamp(0.0, 1.0));
                            } else {
                                // Fall back to a double read in case this
                                // driver reports a real-valued percent.
                                let mut pct_f: f64 = 0.0;
                                if CFNumberGetValue(
                                    value,
                                    13,
                                    &mut pct_f as *mut f64 as *mut c_void,
                                ) {
                                    busy = Some((pct_f / 100.0).clamp(0.0, 1.0));
                                }
                            }
                        }
                        CFRelease(busy_key);
                    }
                    CFRelease(dict);
                }
            }
            IOObjectRelease(service);
            if busy.is_some() {
                break;
            }
        }
        IOObjectRelease(iter);
        busy
    }
}

#[cfg(not(target_os = "macos"))]
fn gpu_busy_fraction() -> Option<f64> {
    None
}

/// Running `--debug` sampler. Fed once per loop iteration (with the
/// iteration's busy-work duration and whether a present happened);
/// renders the overlay lines and, twice a second, one stderr summary.
pub struct Hud {
    ring: [Duration; 120],
    ring_pos: usize,
    sims_in_window: u64,
    presents_in_window: u64,
    skips_in_window: u64,
    window_start: Instant,
    last_cpu: Option<(f64, Instant)>,
    last_phases: [u64; 9],
    gpu_busy: Option<f64>,
    /// The lines from the most recent window roll, stamped onto every
    /// presented buffer until the next roll replaces them. Caching them
    /// (rather than returning them for a one-off stamped present) is
    /// what keeps the overlay on screen: the shared display buffer is
    /// rewritten from the canvas each frame, so a present that is not
    /// re-stamped is overwritten one frame later.
    lines: Vec<String>,
}

impl Hud {
    pub fn new() -> Hud {
        Hud {
            ring: [Duration::ZERO; 120],
            ring_pos: 0,
            sims_in_window: 0,
            presents_in_window: 0,
            skips_in_window: 0,
            window_start: Instant::now(),
            last_cpu: None,
            last_phases: gmrt::timing::snapshot(),
            gpu_busy: None,
            lines: Vec::new(),
        }
    }

    /// One main-loop iteration: `work` is the busy time (frame compute +
    /// present), `presented` whether `update_with_buffer` ran. On a
    /// 500 ms window roll the overlay lines are recomputed, cached in
    /// `self.lines`, and the stderr twin printed; the caller stamps
    /// `self.lines` onto each frame's display buffer before presenting
    /// (see `stamp`), every frame, so the overlay persists instead of
    /// flashing for the one frame a one-off stamped present survives.
    pub fn tick(
        &mut self,
        work: Duration,
        presented: bool,
        live: usize,
        ops: usize,
        skipped: bool,
    ) {
        self.ring[self.ring_pos] = work;
        self.ring_pos = (self.ring_pos + 1) % self.ring.len();
        self.sims_in_window += 1;
        if presented {
            self.presents_in_window += 1;
        }
        if skipped {
            self.skips_in_window += 1;
        }
        let now = Instant::now();
        if now.duration_since(self.window_start) < Duration::from_millis(500) {
            return;
        }
        let window = now.duration_since(self.window_start).as_secs_f64();
        let sim_rate = self.sims_in_window as f64 / window;
        let present_rate = self.presents_in_window as f64 / window;
        let skip_rate = self.skips_in_window as f64 / window;
        let sims = self.sims_in_window.max(1) as f64;
        self.sims_in_window = 0;
        self.presents_in_window = 0;
        self.skips_in_window = 0;
        self.window_start = now;

        // Frametime percentiles over the ring (work time, i.e. excluding
        // the pacing sleep — the busy cost the loop actually pays).
        let n = self.ring.len().min(120);
        let mut samples: Vec<f64> = self.ring[..n]
            .iter()
            .filter(|d| !d.is_zero())
            .map(|d| d.as_secs_f64() * 1e3)
            .collect();
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let pct = |p: f64| -> f64 {
            if samples.is_empty() {
                0.0
            } else {
                samples[((p * (samples.len() - 1) as f64) as usize).min(samples.len() - 1)]
            }
        };
        let (mean, p50, p95) = (
            if samples.is_empty() {
                0.0
            } else {
                samples.iter().sum::<f64>() / samples.len() as f64
            },
            pct(0.50),
            pct(0.95),
        );

        // CPU% from rusage deltas over the window; RSS rides along.
        let (cpu_pct, rss_mb) = match rusage_cpu_rss() {
            Some((cpu, rss)) => {
                let pct = match self.last_cpu {
                    Some((prev_cpu, prev_at)) => {
                        let dt = (now - prev_at).as_secs_f64();
                        if dt > 0.0 {
                            Some(100.0 * (cpu - prev_cpu) / dt)
                        } else {
                            None
                        }
                    }
                    None => None,
                };
                self.last_cpu = Some((cpu, now));
                (pct, Some(rss as f64 / 1e6))
            }
            None => (None, None),
        };

        // Phase deltas since the last report (`gmrt::timing` atomics).
        let now_phases = gmrt::timing::snapshot();
        let mut phase_lines: Vec<String> = Vec::new();
        let total_delta: u64 = now_phases
            .iter()
            .zip(&self.last_phases)
            .map(|(a, b)| a.saturating_sub(*b))
            .sum();
        if total_delta > 0 {
            for (i, &name) in gmrt::timing::PHASES.iter().enumerate() {
                if name == "purge/input" {
                    continue;
                }
                let d = now_phases[i].saturating_sub(self.last_phases[i]) as f64;
                if d > 0.0 {
                    phase_lines.push(format!(
                        "{:<14}{:>6.0}US {:>3.0}%",
                        name.to_ascii_uppercase(),
                        d / 1e3 / sims,
                        100.0 * d / total_delta as f64
                    ));
                }
            }
        }
        self.last_phases = now_phases;

        self.gpu_busy = gpu_busy_fraction();

        let mut lines = vec![
            format!(
                "SIM {:>4.0}/S  PRESENT {:>4.0}/S  REDUNDANT {}",
                sim_rate,
                present_rate,
                present_rate > sim_rate * 1.15,
            ),
            format!("WORK AVG {:>5.2}MS P50 {:>5.2} P95 {:>6.2}", mean, p50, p95),
            format!(
                "CPU {:>5.1}%{}  RSS {:>6.0}MB{}",
                cpu_pct.unwrap_or(0.0),
                if cpu_pct.is_some() { "" } else { "?" },
                rss_mb.unwrap_or(0.0),
                if rss_mb.is_some() { "" } else { "?" },
            ),
            format!("LIVE {} OPS {}", live, ops),
            match self.gpu_busy {
                Some(b) => format!("GPU BUSY {:>4.0}% (DEVICE-WIDE)", b * 100.0),
                None => "GPU BUSY N/A".to_string(),
            },
        ];
        lines.extend(phase_lines);

        // The stderr twin of the overlay: the data is in the terminal
        // log even when the overlay is behind another window.
        let report = format!(
            "[debug] sim {:.0}/s present {:.0}/s skip {:.0}/s work avg {:.2}ms p50 {:.2} p95 {:.2} \
             cpu {} rss {} live {} ops {} gpu {} phases: {}",
            sim_rate,
            present_rate,
            skip_rate,
            mean,
            p50,
            p95,
            cpu_pct.map(|c| format!("{c:.1}%")).unwrap_or_else(|| "n/a".into()),
            rss_mb.map(|r| format!("{r:.0}MB")).unwrap_or_else(|| "n/a".into()),
            live,
            ops,
            self.gpu_busy
                .map(|b| format!("{:.0}% device-wide", b * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            {
                // Deltas were folded into `phase_lines`; reuse the text.
                let mut parts: Vec<String> = Vec::new();
                parts.extend(lines.iter().skip(5).cloned());
                if parts.is_empty() {
                    "n/a (set MONKEYSTORY_FRAME_TIMING=1)".to_string()
                } else {
                    parts.join(" ")
                }
            },
        );
        eprintln!("{report}");
        self.lines = lines;
    }

    /// Stamp the cached overlay lines onto a display buffer (0RGB `u32`
    /// pixels, `width` x `height`), top-left, over a dark backing so the
    /// text stays readable on bright rooms. Call this on the buffer the
    /// loop is about to present, every frame: the buffer is rewritten
    /// from the canvas next frame, so an unstamped present erases the
    /// overlay. A buffer smaller than `width*height` (mid-resize) is
    /// left untouched rather than indexed out of bounds.
    pub fn stamp(&self, buffer: &mut [u32], width: usize, height: usize) {
        if self.lines.is_empty() || buffer.len() < width * height {
            return;
        }
        let text_w = self
            .lines
            .iter()
            .map(|l| l.len() * 4 + 4)
            .max()
            .unwrap_or(0);
        let text_h = self.lines.len() * 7 + 4;
        let x1 = (2 + text_w).min(width);
        let y1 = (2 + text_h).min(height);
        for y in 2..y1 {
            for x in 2..x1 {
                buffer[y * width + x] = 0x00_10_10_10;
            }
        }
        for (i, line) in self.lines.iter().enumerate() {
            draw_text(buffer, width, height, 4, 4 + i * 7, line, 0x00FF00);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_cover_the_labels() {
        for c in "SIMPENTWORKAVGPCPU05.%/MSGRBEUNDLA-0123456789UVWTYK".chars() {
            assert!(font::glyph(c).is_some(), "no glyph for {c}");
        }
    }

    /// Kills: the HUD counters drifting from the frames they summarise.
    /// `tick` counts sims always, presents only when presented; the ring
    /// advances one slot per tick and wraps after 120.
    #[test]
    fn hud_tick_counts_and_wraps() {
        let mut hud = Hud::new();
        hud.tick(Duration::from_millis(1), true, 10, 20, false);
        hud.tick(Duration::from_millis(2), false, 10, 20, true);
        assert_eq!(hud.sims_in_window, 2);
        assert_eq!(hud.presents_in_window, 1, "only the presented tick counts");
        assert_eq!(hud.skips_in_window, 1);
        assert_eq!(hud.ring_pos, 2);
        assert_eq!(hud.ring[1], Duration::from_millis(2));
        for _ in 0..118 {
            hud.tick(Duration::ZERO, false, 0, 0, false);
        }
        assert_eq!(hud.ring_pos, 0, "ring wrapped after 120 ticks");
    }

    #[test]
    fn draw_text_writes_and_clips() {
        let mut buf = vec![0u32; 10 * 6];
        // '9' at x=8: cols 8,9 land inside the 10-wide buffer; col 10 clips.
        draw_text(&mut buf, 10, 6, 8, 4, "98", 0xFF_FF_FF);
        assert_eq!(buf[4 * 10 + 8], 0xFF_FF_FF);
        assert_eq!(buf[4 * 10 + 9], 0xFF_FF_FF);
        // A fully in-bounds draw writes the whole glyph row.
        let mut buf = vec![0u32; 10 * 6];
        draw_text(&mut buf, 10, 6, 0, 0, "8", 0xFF_FF_FF);
        assert_eq!(buf[0], 0xFF_FF_FF);
        assert_eq!(buf[2], 0xFF_FF_FF);
        assert_eq!(buf[1], 0xFF_FF_FF);
    }
}
