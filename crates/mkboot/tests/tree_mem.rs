//! Task 2 (web port): the in-memory tree loader must produce the same
//! `Game` as the filesystem loader — same slots, names, room order, and
//! lazy sprite resolution. Skips (labelled, not failed) when `./gamedata`
//! is absent, matching the MONKEYSTORY_EXE-blocked fixture policy.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn gamedata_dir() -> Option<PathBuf> {
    // Tests run with cwd = workspace root for this crate? Cargo runs test
    // binaries with cwd = package root? Actually cwd is workspace root
    // when run via cargo test -p mkboot? It is the package dir. Probe both.
    for cand in ["gamedata", "../../gamedata", "../../../gamedata"] {
        let p = PathBuf::from(cand);
        if p.join("index.bin").is_file() {
            return Some(p);
        }
    }
    None
}

fn collect(dir: &Path) -> HashMap<String, Arc<[u8]>> {
    let mut map: HashMap<String, Arc<[u8]>> = HashMap::new();
    fn walk(base: &Path, dir: &Path, map: &mut HashMap<String, Arc<[u8]>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                walk(base, &path, map);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let bytes: Arc<[u8]> = std::fs::read(&path).unwrap().into();
                map.insert(rel, bytes);
            }
        }
    }
    walk(dir, dir, &mut map);
    map
}

#[test]
fn load_tree_from_matches_load_tree() {
    let Some(dir) = gamedata_dir() else {
        eprintln!("SKIP: ./gamedata tree absent (fixture suite BLOCKED, not passed)");
        return;
    };
    let files = collect(&dir);
    assert!(
        files.contains_key("index.bin"),
        "index.bin missing from collected tree"
    );
    assert!(
        files.contains_key("records.bin"),
        "records.bin missing from collected tree"
    );

    let fs_game = mkboot::tree::load_tree(&dir).expect("fs load_tree");
    let read = |path: &str| files.get(path).map(Arc::clone);
    let mem_game = mkboot::tree::load_tree_from(&read).expect("in-memory load_tree_from");

    // Room order identical.
    assert_eq!(
        fs_game.room_order, mem_game.room_order,
        "room_order differs"
    );
    // Slot counts identical.
    assert_eq!(
        fs_game.rooms.len(),
        mem_game.rooms.len(),
        "rooms slot count differs"
    );
    assert_eq!(
        fs_game.sprites.len(),
        mem_game.sprites.len(),
        "sprites slot count differs"
    );
    assert_eq!(
        fs_game.objects.len(),
        mem_game.objects.len(),
        "objects slot count differs"
    );
    assert_eq!(
        fs_game.sounds.len(),
        mem_game.sounds.len(),
        "sounds slot count differs"
    );
    // First ordered room: same name + dims.
    let first = *fs_game.room_order.first().expect("room_order non-empty") as usize;
    let fs_room = fs_game.rooms[first]
        .as_ref()
        .expect("first room present (fs)");
    let mem_room = mem_game.rooms[first]
        .as_ref()
        .expect("first room present (mem)");
    assert_eq!(fs_room.name, mem_room.name);
    assert_eq!(
        (fs_room.width, fs_room.height),
        (mem_room.width, mem_room.height)
    );
    // A lazy sprite frame resolves identically (dims + pixel bytes length).
    let (fs_spr, mem_spr) = fs_game
        .sprites
        .iter()
        .zip(mem_game.sprites.iter())
        .find_map(|(a, b)| match (a, b) {
            (Some(a), Some(b)) if !a.frames.is_empty() => Some((a, b)),
            _ => None,
        })
        .expect("a sprite with frames exists");
    let (fw, fh) = (fs_spr.frames[0].width, fs_spr.frames[0].height);
    let (mw, mh) = (mem_spr.frames[0].width, mem_spr.frames[0].height);
    assert_eq!((fw, fh), (mw, mh), "lazy sprite dims differ");
    let fpx = fs_spr.frames[0].pixels();
    let mpx = mem_spr.frames[0].pixels();
    assert_eq!(fpx.len(), mpx.len(), "resolved pixel length differs");
    assert_eq!(&*fpx, &*mpx, "resolved pixels differ byte-wise");
}
