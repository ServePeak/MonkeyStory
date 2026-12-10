//! Profile the resident footprint of the real game data, by class.
//!
//! Uses the app's `load_game` path (streaming decode, no retained
//! container), then reports live RSS (VmRSS) after each stage: load,
//! texture-table build, first world build (which warms the sound table,
//! script cache and collision table), a second world build, and after
//! `Game::shed_payloads()`. glibc does not return freed pages, so the
//! peak is the number that matters.

fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut rss = 0u64;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    rss
}

fn stage(label: &str) {
    println!("{label}: {} MB", rss_kb() / 1024);
}

fn run(path: &std::path::Path, label: &str) {
    let t0 = std::time::Instant::now();
    let r = mkboot::load_path(path);
    match r {
        Ok(game) => {
            let title = game.rooms.get(game.room_order[0] as usize).and_then(|r| r.clone());
            let n = title.map(|t| mkboot::world(&game, &t).map(|w| w.count()).unwrap_or(usize::MAX)).unwrap_or(usize::MAX);
            println!("{label}: load+world {} ms, instances {}, RSS {} MB", t0.elapsed().as_millis(), n, rss_kb() / 1024);
        }
        Err(e) => println!("{label}: FAILED {e}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // argv[1] = tree dir to also measure; exe from env, same as before.
    if let Some(tree) = std::env::args().nth(1) {
        if tree == "only-tree" {
            run(std::path::Path::new(&std::env::args().nth(2).unwrap()), "tree-only fresh");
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
        run(std::path::Path::new(&tree), "tree (same process, RSS already at peak)");
    }
    Ok(())
}
