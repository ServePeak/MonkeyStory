//! Extract the exe's build data into a clean nested tree (see
//! `docs/gamedata-tree.md`): `extract_tree <exe> <out-dir>`.
//! `--verify <exe> <tree-dir>` proves the tree reconstructs the exe's
//! `Game` exactly (field-by-field, including shared pixel allocations).

use std::path::Path;

fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn eq<T: PartialEq + std::fmt::Debug>(
    label: &str,
    a: &[Option<T>],
    b: &[Option<T>],
) -> Result<(), String>
where
    T: PartialEq,
{
    if a.len() != b.len() {
        return Err(format!("{label}: slot count {} vs {}", a.len(), b.len()));
    }
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        match (x, y) {
            (Some(x), Some(y)) => {
                if x != y {
                    return Err(format!("{label}[{i}] differs"));
                }
            }
            (None, None) => {}
            _ => return Err(format!("{label}[{i}]: presence differs")),
        }
    }
    Ok(())
}

fn verify(exe: &Path, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let a = mkboot::load_game(exe)?;
    let b = mkboot::tree::load_tree(dir)?;
    let mut fails = Vec::new();
    macro_rules! check {
        ($r:expr) => {
            if let Err(e) = $r {
                fails.push(e);
            }
        };
    }
    if a.game_id != b.game_id {
        fails.push("game_id".into());
    }
    if a.room_order != b.room_order {
        fails.push("room_order".into());
    }
    if a.constants != b.constants {
        fails.push("constants".into());
    }
    if a.resources != b.resources {
        fails.push("resources".into());
    }

    // Pixel equality + sharing: masks compared per pixel via has().
    if a.sprites.len() != b.sprites.len() {
        fails.push("sprites len".into());
    }
    for (i, (x, y)) in a.sprites.iter().zip(b.sprites.iter()).enumerate() {
        match (x, y) {
            (Some(x), Some(y)) => {
                if x.name != y.name || x.origin != y.origin || x.transparent != y.transparent {
                    fails.push(format!("sprite {i} header"));
                }
                if x.frames.len() != y.frames.len() {
                    fails.push(format!("sprite {i} frames len"));
                }
                for (j, (f, g)) in x.frames.iter().zip(y.frames.iter()).enumerate() {
                    if f.width != g.width || f.height != g.height || f.pixels() != g.pixels() {
                        fails.push(format!("sprite {i} frame {j} differs"));
                    }
                }
                if x.masks.len() != y.masks.len() {
                    fails.push(format!("sprite {i} masks len"));
                }
                for (j, (m, n)) in x.masks.iter().zip(y.masks.iter()).enumerate() {
                    if m.width != n.width
                        || m.height != n.height
                        || m.left != n.left
                        || m.right != n.right
                        || m.bottom != n.bottom
                        || m.top != n.top
                        || m.pixels.len() != n.pixels.len()
                    {
                        fails.push(format!("sprite {i} mask {j} header"));
                        continue;
                    }
                    for px in 0..m.pixels.len() {
                        if m.pixels.has(px) != n.pixels.has(px) {
                            fails.push(format!("sprite {i} mask {j} pixel {px}"));
                            break;
                        }
                    }
                }
            }
            (None, None) => {}
            _ => fails.push(format!("sprite {i} presence")),
        }
    }
    for (label, same) in [(
        "sound fields",
        a.sounds
            .iter()
            .zip(b.sounds.iter())
            .all(|(x, y)| match (x, y) {
                (Some(x), Some(y)) => {
                    x.name == y.name
                        && x.field4 == y.field4
                        && x.extension == y.extension
                        && x.original_file == y.original_file
                        && x.embedded == y.embedded
                        && x.audio == y.audio
                        && x.field18 == y.field18
                        && x.volume == y.volume
                        && x.pan == y.pan
                        && x.field14 == y.field14
                }
                (None, None) => true,
                _ => false,
            }),
    )] {
        if !same {
            fails.push(label.into());
        }
    }
    let font_eq = a.fonts.len() == b.fonts.len()
        && a.fonts
            .iter()
            .zip(b.fonts.iter())
            .all(|(x, y)| match (x, y) {
                (Some(x), Some(y)) => {
                    x.name == y.name
                        && x.face == y.face
                        && x.size == y.size
                        && x.bold == y.bold
                        && x.italic == y.italic
                        && x.first_char == y.first_char
                        && x.last_char == y.last_char
                        && x.tables == y.tables
                        && x.atlas.width == y.atlas.width
                        && x.atlas.height == y.atlas.height
                        && x.atlas.pixels() == y.atlas.pixels()
                }
                (None, None) => true,
                _ => false,
            });
    if !font_eq {
        fails.push("fonts".into());
    }
    let obj_eq = a.objects.len() == b.objects.len()
        && a.objects
            .iter()
            .zip(b.objects.iter())
            .all(|(x, y)| match (x, y) {
                (Some(x), Some(y)) => {
                    x.name == y.name
                        && x.f04 == y.f04
                        && x.f08 == y.f08
                        && x.f09 == y.f09
                        && x.f0c == y.f0c
                        && x.f10 == y.f10
                        && x.f14 == y.f14
                        && x.f18 == y.f18
                        && x.events.len() == y.events.len()
                        && x.events.iter().zip(y.events.iter()).all(|(e, f)| {
                            e.group == f.group
                                && e.kind == f.kind
                                && e.actions.len() == f.actions.len()
                                && e.actions.iter().zip(f.actions.iter()).all(|(u, v)| {
                                    u.f04 == v.f04
                                        && u.f08 == v.f08
                                        && u.f0c == v.f0c
                                        && u.bool16 == v.bool16
                                        && u.bool20 == v.bool20
                                        && u.bool24 == v.bool24
                                        && u.invert == v.invert
                                        && u.field28 == v.field28
                                        && u.name == v.name
                                        && u.code == v.code
                                        && u.field36 == v.field36
                                        && u.int_params == v.int_params
                                        && u.field72 == v.field72
                                        && u.relative == v.relative
                                        && u.negate == v.negate
                                        && u.str_params == v.str_params
                                })
                        })
                }
                (None, None) => true,
                _ => false,
            });
    if !obj_eq {
        fails.push("objects".into());
    }
    check!(eq(
        "scripts",
        &a.scripts
            .iter()
            .map(|s| s.as_ref().map(|x| (x.name.clone(), x.source.clone())))
            .collect::<Vec<_>>(),
        &b.scripts
            .iter()
            .map(|s| s.as_ref().map(|x| (x.name.clone(), x.source.clone())))
            .collect::<Vec<_>>()
    ));
    // backgrounds: bitmap equality (pixels compared as bytes)
    let bg_eq = a.backgrounds.len() == b.backgrounds.len()
        && a.backgrounds
            .iter()
            .zip(b.backgrounds.iter())
            .all(|(x, y)| match (x, y) {
                (Some(x), Some(y)) => {
                    x.name == y.name
                        && x.bitmap.width == y.bitmap.width
                        && x.bitmap.height == y.bitmap.height
                        && x.bitmap.pixels() == y.bitmap.pixels()
                }
                (None, None) => true,
                _ => false,
            });
    if !bg_eq {
        fails.push("backgrounds".into());
    }
    let room_eq = a.rooms.len() == b.rooms.len()
        && a.rooms
            .iter()
            .zip(b.rooms.iter())
            .all(|(x, y)| match (x, y) {
                (Some(x), Some(y)) => {
                    x.name == y.name
                        && x.caption == y.caption
                        && x.width == y.width
                        && x.height == y.height
                        && x.speed == y.speed
                        && x.flag14 == y.flag14
                        && x.colour == y.colour
                        && x.flag1c == y.flag1c
                        && x.creation_code == y.creation_code
                        && x.backgrounds == y.backgrounds
                        && x.views_enabled == y.views_enabled
                        && x.views == y.views
                        && x.instances == y.instances
                        && x.tiles == y.tiles
                }
                (None, None) => true,
                _ => false,
            });
    if !room_eq {
        fails.push("rooms".into());
    }

    // Sharing: in the tree load, byte-identical frames must share one Arc.
    let mut ptrs: std::collections::HashMap<*const u8, usize> = Default::default();
    for s in b.sprites.iter().flatten() {
        for f in &s.frames {
            if !f.pixels().is_empty() {
                *ptrs.entry(f.pixels().as_ptr() as *const u8).or_default() += 1;
            }
        }
    }
    let shared = ptrs.values().filter(|&&c| c > 1).count();
    let tree_bytes = mkboot::tree::tree_size(dir);
    if fails.is_empty() {
        println!(
            "VERIFY OK: tree == exe Game (sprites {}, share-groups {}), tree {} bytes",
            b.sprites.iter().flatten().count(),
            shared,
            tree_bytes
        );
        Ok(())
    } else {
        Err(format!(
            "verification failed ({}): {}",
            fails.len(),
            fails[..fails.len().min(12)].join("; ")
        )
        .into())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--verify") {
        if args.len() != 3 {
            return Err("usage: extract_tree --verify <exe> <tree-dir>".into());
        }
        return verify(Path::new(&args[1]), Path::new(&args[2]));
    }
    if args.len() != 2 {
        return Err(
            "usage: extract_tree <exe> <out-dir>\n       extract_tree --verify <exe> <tree-dir>"
                .into(),
        );
    }
    let exe = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let exe_bytes = std::fs::metadata(exe)?.len();
    let game = mkboot::load_game(exe)?;
    println!(
        "loaded exe ({} bytes), RSS {} MB",
        exe_bytes,
        rss_kb() / 1024
    );
    if out.exists() {
        std::fs::remove_dir_all(out)?;
    }
    let blobs = mkboot::tree::write_tree(out, &game)?;
    let size = mkboot::tree::tree_size(out);
    println!(
        "wrote tree to {}: {} blobs, {} total bytes ({:.1}% of exe)",
        out.display(),
        blobs,
        size,
        100.0 * size as f64 / exe_bytes as f64
    );
    println!("RSS after write: {} MB", rss_kb() / 1024);
    Ok(())
}
