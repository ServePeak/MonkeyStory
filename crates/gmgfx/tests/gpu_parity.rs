//! Task 8: the GPU path against the rasterizer, pixel for pixel.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, Blend};
use gmgfx::texture::Texture;
use gmgfx::wgpu_renderer::GpuRenderer;

fn checker(size: u32) -> Texture {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let on = (x + y) % 2 == 0;
            px.extend_from_slice(if on { &[40, 120, 200, 255] } else { &[200, 80, 40, 255] });
        }
    }
    Texture { width: size, height: size, pixels: px }
}

#[test]
fn the_gpu_draws_what_the_rasterizer_draws() {
    let Some(gpu) = pollster::block_on(GpuRenderer::new()) else {
        eprintln!("skipped: no GPU adapter available on this machine");
        return;
    };
    let tex = checker(4);
    let start = {
        let mut c = Canvas::new(16, 16);
        c.fill_gm_colour(0x0080_8080);
        c
    };
    let mut cpu = start.clone();
    blit(&mut cpu, &tex, 2.0, 2.0, 1.0, 1.0, Blend::Normal);
    let gpu_px = gpu.draw_quad(&start, &tex.pixels, (4, 4), (2.0, 2.0), (1.0, 1.0));
    assert_eq!(gpu_px.len(), cpu.pixels.len(), "the readback is the whole frame");
    let mut mismatches = 0;
    for (i, (a, b)) in gpu_px.iter().zip(cpu.pixels.iter()).enumerate() {
        if a != b {
            if mismatches < 5 {
                let p = i / 4;
                eprintln!("mismatch at ({}, {}) gpu {:#x} cpu {:#x}", p % 16, p / 16, a, b);
            }
            mismatches += 1;
        }
    }
    assert_eq!(mismatches, 0, "the GPU and the rasterizer agree on every byte");
}
