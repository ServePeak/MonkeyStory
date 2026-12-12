//! Probe `mkboot::load_path` over the layouts the shells may hand it:
//! a clean tree, a mis-nested tree (tree inside tree), and the exe.
//! Usage: load_path_probe <tree> [exe]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let tree = std::path::PathBuf::from(&args[1]);

    // 1) clean tree
    let g = mkboot::load_path(&tree)?;
    println!(
        "clean tree: sprites={} sounds={} backgrounds={} rooms={}",
        g.sprites.len(),
        g.sounds.len(),
        g.backgrounds.len(),
        g.rooms.len()
    );

    // 2) mis-nested: outer/gamedata/<tree contents>
    let outer = std::path::PathBuf::from("/tmp/ms_misnested");
    let _ = std::fs::remove_dir_all(&outer);
    std::fs::create_dir_all(outer.join("gamedata"))?;
    for name in ["index.bin", "records.bin"] {
        std::fs::copy(tree.join(name), outer.join("gamedata").join(name))?;
    }
    // blobs: symlink the whole dir in (load only touches them lazily for
    // fonts; sprites/backgrounds resolve on demand, so a link suffices)
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        std::fs::canonicalize(tree.join("blobs"))?,
        outer.join("gamedata").join("blobs"),
    )?;
    let g2 = mkboot::load_path(&outer.join("gamedata"))?;
    println!(
        "mis-nested: sprites={} sounds={} backgrounds={} rooms={}",
        g2.sprites.len(),
        g2.sounds.len(),
        g2.backgrounds.len(),
        g2.rooms.len()
    );
    assert_eq!(g.sprites.len(), g2.sprites.len());

    // 3) empty dir: clear error, not a bare Os NotFound
    let empty = std::path::PathBuf::from("/tmp/ms_empty_gamedata");
    let _ = std::fs::remove_dir_all(&empty);
    std::fs::create_dir_all(&empty)?;
    match mkboot::load_path(&empty) {
        Ok(_) => println!("empty dir: LOADED (unexpected!)"),
        Err(e) => println!("empty dir: error as expected: {e}"),
    }

    // 4) exe path, when given
    if args.len() > 2 {
        let g3 = mkboot::load_path(std::path::Path::new(&args[2]))?;
        println!(
            "exe: sprites={} sounds={} backgrounds={} rooms={}",
            g3.sprites.len(),
            g3.sounds.len(),
            g3.backgrounds.len(),
            g3.rooms.len()
        );
    }
    println!("LOAD_PATH_PROBE_OK");
    Ok(())
}
