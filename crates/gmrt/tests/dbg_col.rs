#[test]
fn dbg_pair() {
    let mut w = gmrt::world::World::default();
    let mut a_def = gmrt::world::ObjectDef {
        name: "a".into(), parent: -1, sprite: 0, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false,
        events: vec![gmdata::object::Event { group: 4, kind: 1, actions: vec![] }],
    };
    let _ = &mut a_def;
    w.objects.push(a_def);
    w.objects.push(gmrt::world::ObjectDef {
        name: "b".into(), parent: -1, sprite: 0, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false, events: vec![],
    });
    w.sprites.insert(0, gmrt::world::SpriteInfo { width: 8.0, height: 8.0, xorigin: 0.0, yorigin: 0.0, masks: vec![] });
    let a = w.create(0);
    let b = w.create(1);
    eprintln!("a={} b={} boxes={:?}", a, b, w.boxes());
    eprintln!("has_ev(0,1)={} has_ev(1,0)={}", 
        w.objects[0].events.iter().any(|e| e.group == 4 && e.kind == 1),
        w.objects[1].events.iter().any(|e| e.group == 4 && e.kind == 0));
    let boxes = w.boxes();
    let objs: Vec<usize> = boxes.iter().filter_map(|(id, _)| w.get_ref(*id).map(|i| i.object)).collect();
    eprintln!("objs={objs:?} overlap={}", boxes[0].1.overlaps(&boxes[1].1));
    eprintln!("collides={}", w.collides(a, b));
}

#[test]
fn dbg_phase() {
    let mut w = gmrt::world::World::default();
    w.objects.push(gmrt::world::ObjectDef {
        name: "a".into(), parent: -1, sprite: 0, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false,
        events: vec![gmdata::object::Event { group: 4, kind: 1, actions: vec![] }],
    });
    w.objects.push(gmrt::world::ObjectDef {
        name: "b".into(), parent: -1, sprite: 0, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false, events: vec![],
    });
    w.sprites.insert(0, gmrt::world::SpriteInfo { width: 8.0, height: 8.0, xorigin: 0.0, yorigin: 0.0, masks: vec![] });
    let _a = w.create(0);
    let _b = w.create(1);
    let pairs = gmrt::collision::phase(&mut w).unwrap();
    eprintln!("phase pairs = {}", pairs.len());
}
