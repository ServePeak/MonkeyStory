//! Object 662 (blastanimation): who creates it?
use gmdata::fixtures::executable;

#[test]
fn blast_creator() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    if let Some(Some(o)) = game.objects.get(662) {
        println!("object 662 = {}", o.name);
    }
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.name == "action_create_object"
                    && a.str_params.first().map(|s| s == "662").unwrap_or(false)
                {
                    println!("object {} '{}' event {}/{} creates 662", i, o.name, e.group, e.kind);
                }
                if a.code.contains("instance_create") && (a.code.contains("blastanimation") || a.code.contains("662")) {
                    println!("object {} '{}' event {}/{} GML: {:?}", i, o.name, e.group, e.kind,
                        a.code.lines().filter(|l| l.contains("662") || l.contains("blastanimation")).take(2).collect::<Vec<_>>());
                }
            }
        }
    }
    println!("done");
}

#[test]
fn blast_creator_gml() {
    // The GML creates it by name or by number - search everything.
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.code.contains("instance_create") {
                    for line in a.code.lines() {
                        if line.contains("instance_create") && (line.contains("662") || line.to_lowercase().contains("blast")) {
                            println!("obj {} '{}' {}/{}: {}", i, o.name, e.group, e.kind, line.trim());
                        }
                    }
                }
            }
        }
    }
    for (i, s) in game.scripts.iter().enumerate() {
        let Some(s) = s.as_ref() else { continue };
        for line in s.source.lines() {
            if line.contains("instance_create") && (line.contains("662") || line.to_lowercase().contains("blast")) {
                println!("script {}: {}", i, line.trim());
            }
        }
    }
    println!("done");
}
