//! Profile the resident footprint of the real game data, by class.
//!
//! Uses the app's `load_game` path (streaming decode, no retained
//! container), then reports RSS after each stage: load, texture-table
//! build, first world build (which warms the sound table, script cache
//! and collision table), a second world build, and after
//! `Game::shed_payloads()`. Linux/Windows read live RSS; macOS/iOS/
//! Android read the `getrusage` PEAK (monotone — stages after the peak
//! cannot go down, so read them as peak-so-far). The peak is the number
//! that matters either way.
//!
//! Tree-only: `mem_profile only-tree <dir>` (no exe needed).

/// Current RSS in KiB. Linux: `/proc/self/status` VmRSS (live).
/// macOS/BSD: `getrusage(RUSAGE_SELF).ru_maxrss` is the PEAK (bytes
/// on macOS, KiB elsewhere) — live RSS needs `task_info`, so on those
/// platforms the stage numbers are monotone peaks, labelled as such.
/// Windows: `GetProcessMemoryInfo` working set (live).
#[cfg(target_os = "linux")]
fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut rss = 0u64;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    rss
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
fn rss_kb() -> u64 {
    // SAFETY: zeroed rusage, RUSAGE_SELF=0; ru_maxrss units are bytes on
    // macOS/iOS and KiB on Android/BSD — convert KiB regardless (macOS
    // byte counts divide cleanly; off-by-1024 noted in stage labels).
    unsafe {
        let mut ru: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut ru) != 0 {
            return 0;
        }
        let bytes = ru.ru_maxrss as u64;
        #[cfg(target_os = "android")]
        {
            bytes
        }
        #[cfg(not(target_os = "android"))]
        {
            bytes / 1024
        }
    }
}

#[cfg(target_os = "windows")]
fn rss_kb() -> u64 {
    use std::ffi::c_void;
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged: usize,
        quota_paged: usize,
        peak_pagefile: usize,
        pagefile: usize,
    }
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(h: *mut c_void, c: *mut Counters, cb: u32) -> i32;
    }
    unsafe {
        let mut c = Counters {
            cb: std::mem::size_of::<Counters>() as u32,
            page_fault_count: 0,
            peak_working_set: 0,
            working_set: 0,
            quota_peak_paged: 0,
            quota_paged: 0,
            peak_pagefile: 0,
            pagefile: 0,
        };
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) == 0 {
            return 0;
        }
        (c.working_set / 1024) as u64
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "ios",
    target_os = "android",
    target_os = "windows"
)))]
fn rss_kb() -> u64 {
    0
}

fn stage(label: &str) {
    println!("{label}: {} MB", rss_kb() / 1024);
}

fn run(path: &std::path::Path, label: &str) {
    let t0 = std::time::Instant::now();
    let r = mkboot::load_path(path);
    match r {
        Ok(game) => {
            let title = game
                .rooms
                .get(game.room_order[0] as usize)
                .and_then(|r| r.clone());
            let n = title
                .map(|t| {
                    mkboot::world(&game, &t)
                        .map(|w| w.count())
                        .unwrap_or(usize::MAX)
                })
                .unwrap_or(usize::MAX);
            println!(
                "{label}: load+world {} ms, instances {}, RSS {} MB",
                t0.elapsed().as_millis(),
                n,
                rss_kb() / 1024
            );
        }
        Err(e) => println!("{label}: FAILED {e}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // argv[1] = tree dir to also measure; exe from env, same as before.
    if let Some(tree) = std::env::args().nth(1) {
        if tree == "only-tree" {
            run(
                std::path::Path::new(&std::env::args().nth(2).unwrap()),
                "tree-only fresh",
            );
            return Ok(());
        }
    }
    let exe = std::env::var("MONKEYSTORY_EXE")?;
    let mut game = mkboot::load_game(std::path::Path::new(&exe))?;
    stage("after load_game");

    let textures = mkboot::textures(&game);
    let bgs = mkboot::backgrounds(&game);
    stage("after texture builds");

    let title = game
        .rooms
        .get(game.room_order[0] as usize)
        .and_then(|r| r.clone())
        .ok_or("missing title room")?;
    let world = mkboot::world(&game, &title)?;
    stage("after first world() (sound table + scripts + collision warm)");

    let world2 = mkboot::world(&game, &title)?;
    stage("after second world() (caches warm)");

    game.shed_payloads();
    stage("after shed_payloads");

    // A world built after the shed must still work: sprite metadata is kept.
    let world3 = mkboot::world(&game, &title)?;
    stage("after third world() post-shed");
    println!("post-shed world instances: {}", world3.count());

    drop(world);
    drop(world2);
    drop(world3);
    drop(textures);
    drop(bgs);
    stage("after dropping worlds + tables");
    if let Some(tree) = std::env::args().nth(1) {
        // NOTE: same-process RSS is monotone on glibc; the tree number is a
        // fresh-process figure only if run standalone (see below).
        run(
            std::path::Path::new(&tree),
            "tree (same process, RSS already at peak)",
        );
    }
    Ok(())
}
