fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            gmdata::fixtures::executable().expect("MONKEYSTORY_EXE (or the repo-local exe)")
        });
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let texs = mkboot::textures(&game);
    let frames = texs.get(&26).expect("sprite 26");
    let t = &frames[0];
    println!("sprite 26 frame 0: {}x{}", t.width, t.height);
    // Sample a horizontal run through a glyph edge (canvas y=62 maps into
    // the sprite at y = 62-56+origin_y - origin... print the top rows' alpha
    // pattern instead: the alpha histogram of the whole texture.
    let mut hist = [0u32; 8];
    for px in t.pixels().chunks_exact(4) {
        hist[(px[3] >> 5) as usize] += 1;
    }
    println!("alpha histogram (per 32): {:?}", hist);
}
