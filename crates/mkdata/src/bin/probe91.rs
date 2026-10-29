fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE")
        .unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let texs = mkboot::textures(&game);
    for slot in [5i32, 91] {
        match texs.get(&slot) {
            Some(frames) => println!(
                "sprite {slot}: {} frames, frame0 {}x{}",
                frames.len(),
                frames[0].width,
                frames[0].height
            ),
            None => println!("sprite {slot}: MISSING"),
        }
    }
}
