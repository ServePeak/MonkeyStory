#[test]
fn probe_bg143_pixels() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let b = game.backgrounds[143].as_ref().unwrap();
    let px = &b.bitmap.pixels;
    println!("size {}x{} px {}", b.bitmap.width, b.bitmap.height, px.len());
    // pixel format: BGRA? RGBA? Count non-transparent and non-black.
    let mut black = 0; let mut other = 0; let mut zero_alpha = 0;
    for p in px.chunks(4) {
        if p[3] == 0 { zero_alpha += 1; }
        else if p[0] == 0 && p[1] == 0 && p[2] == 0 { black += 1; }
        else { other += 1; }
    }
    println!("zero_alpha {} black {} other {}", zero_alpha, black, other);
    println!("first 16 bytes: {:?}", &px[..16]);
}
