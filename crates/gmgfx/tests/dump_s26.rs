//! Dump the port's sprite-26 texture (RGB + alpha) for the decode
//! comparison against the twin's.
#[test]
fn dump_sprite26() {
    let exe = std::env::var("MONKEYSTORY_EXE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            gmdata::fixtures::executable().expect("MONKEYSTORY_EXE (or the repo-local exe)")
        });
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let texs = mkboot::textures(&game);
    let frames = texs.get(&26).expect("sprite 26");
    let t = &frames[0];
    let mut out = format!("P6\n{} {}\n255\n", t.width, t.height).into_bytes();
    for px in t.pixels().as_chunks::<4>().0 {
        out.push(px[2]);
        out.push(px[1]);
        out.push(px[0]);
    }
    for px in t.pixels().as_chunks::<4>().0 {
        out.push(px[3]);
    }
    std::fs::write("/tmp/port_s26.ppm", out).unwrap();
    println!("port sprite 26: {}x{}", t.width, t.height);
}
