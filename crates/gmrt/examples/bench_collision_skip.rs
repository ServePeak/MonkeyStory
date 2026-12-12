//! Pass-22 probe: cost of the grid-skip pieces in isolation on the real
//! cage (615 instances). Times `get_ref` + inert-set lookup per box per
//! phase, and `has_partner` over all objects, against a collision phase
//! with an empty collision table (inert set empty -> same grid as before).

use std::time::Instant;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    let mut w = mkboot::booted_world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    let _ = w.collision_table.get_or_insert_with(|| {
        std::sync::Arc::new(gmrt::collision_table::CollisionTable::from_defs(&w.objects))
    });
    let table = w.collision_table.clone().unwrap();
    let boxes: Vec<(i32, gmrt::collision::Box2)> = w.boxes().iter().cloned().collect();
    println!(
        "boxes={} objects={} inert={}",
        boxes.len(),
        w.objects.len(),
        table.inert_objects().len()
    );
    let inert_count = boxes
        .iter()
        .filter(|(id, _)| {
            w.get_ref(*id)
                .map(|i| table.inert_objects().contains(&i.object))
                .unwrap_or(false)
        })
        .count();
    println!("inert boxes: {inert_count}/{}", boxes.len());
    // A: bare get_ref over all boxes x 2000
    let t = Instant::now();
    let mut acc = 0usize;
    for _ in 0..2000 {
        for (id, _) in &boxes {
            acc += w.get_ref(*id).map(|i| i.object).unwrap_or(usize::MAX);
        }
    }
    println!(
        "get_ref per box {:.2} us (acc={acc})",
        t.elapsed().as_secs_f64() * 1e6 / (2000.0 * boxes.len() as f64)
    );
    // B: get_ref + HashSet contains
    let set = table.inert_objects();
    let t = Instant::now();
    let mut acc = 0usize;
    for _ in 0..2000 {
        for (id, _) in &boxes {
            if let Some(i) = w.get_ref(*id) {
                acc += set.contains(&i.object) as usize;
            }
        }
    }
    println!(
        "get_ref+contains per box {:.2} us (acc={acc})",
        t.elapsed().as_secs_f64() * 1e6 / (2000.0 * boxes.len() as f64)
    );
    // C: has_partner full scan
    let t = Instant::now();
    let mut acc = 0usize;
    for _ in 0..200 {
        for o in 0..w.objects.len() {
            acc += table.has_partner(o) as usize;
        }
    }
    println!(
        "has_partner all objects {:.1} us/call-set (acc={acc})",
        t.elapsed().as_secs_f64() * 1e6 / 200.0
    );
    // D: collision phase with table present (skip active) vs table cleared
    for label in ["with-table", "no-table"] {
        if label == "no-table" {
            w.collision_table = None;
        } else {
            w.collision_table = Some(table.clone());
        }
        let t = Instant::now();
        let frames = 200;
        for input_i in 0..frames {
            let _ = input_i;
            gmrt::collision::phase(&mut w).unwrap();
        }
        println!(
            "phase {label}: {:.1} us/phase",
            t.elapsed().as_secs_f64() * 1e6 / frames as f64
        );
    }
}
