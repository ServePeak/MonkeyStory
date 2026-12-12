use std::collections::HashMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "gamedata".into());
    let game = mkboot::load_path(std::path::Path::new(&dir))?;
    let sprites: Vec<_> = game.sprites.iter().flatten().collect();
    let frames: Vec<_> = sprites.iter().flat_map(|s| s.frames.iter()).collect();
    println!("sprites={} frames={}", sprites.len(), frames.len());
    let mut dims: HashMap<(u32, u32), usize> = HashMap::new();
    let mut px: Vec<u64> = frames
        .iter()
        .map(|f| f.width as u64 * f.height as u64)
        .collect();
    for f in &frames {
        *dims.entry((f.width, f.height)).or_default() += 1;
    }
    px.sort();
    let pct = |p: f64| px[((px.len() as f64 * p) as usize).min(px.len() - 1)];
    println!(
        "frame px: min={} p25={} median={} p75={} p95={} max={}",
        px[0],
        pct(0.25),
        pct(0.5),
        pct(0.75),
        pct(0.95),
        px[px.len() - 1]
    );
    let mut top: Vec<_> = dims.iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    print!("common dims: ");
    for ((w, h), n) in top.iter().take(8) {
        print!("{w}x{h}x{n} ");
    }
    println!();
    // frames per sprite
    let mut fps: HashMap<usize, usize> = HashMap::new();
    for s in &sprites {
        *fps.entry(s.frames.len()).or_default() += 1;
    }
    let mut v: Vec<_> = fps.iter().collect();
    v.sort();
    print!("frames/sprite: ");
    for (k, n) in v {
        print!("{k}:{n} ");
    }
    println!();
    // backgrounds
    let bgs: Vec<_> = game.backgrounds.iter().flatten().collect();
    println!("backgrounds={}", bgs.len());
    let mut bd: Vec<_> = bgs
        .iter()
        .map(|b| (b.bitmap.width, b.bitmap.height))
        .collect();
    bd.sort();
    bd.dedup();
    print!("bg dims sample: ");
    for (w, h) in bd.iter().take(10) {
        print!("{w}x{h} ");
    }
    println!();
    // largest frames by bytes
    let mut big: Vec<_> = frames
        .iter()
        .enumerate()
        .map(|(i, f)| (f.width as u64 * f.height as u64 * 4, i, f.width, f.height))
        .collect();
    big.sort_by_key(|x| std::cmp::Reverse(x.0));
    print!("largest frames (bytes,w,h): ");
    for (b, _, w, h) in big.iter().take(8) {
        print!("{b}({w}x{h}) ");
    }
    println!();
    // transparent share overall
    let (mut tot, mut a0) = (0u64, 0u64);
    for f in &frames {
        tot += (f.pixels().len() / 4) as u64;
        for c in f.pixels().chunks_exact(4) {
            if c[3] == 0 {
                a0 += 1;
            }
        }
    }
    println!(
        "pixels={tot} alpha0={a0} ({:.1}%)",
        100.0 * a0 as f64 / tot as f64
    );
    Ok(())
}
