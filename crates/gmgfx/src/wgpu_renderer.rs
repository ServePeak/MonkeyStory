//! The GPU path, matched to the rasterizer.
//!
//! It draws the same quads the rasterizer blits: one instanced draw per sprite
//! placement, nearest sampling, alpha blend. The acceptance test renders a frame
//! both ways and compares the pixels, so this backend has no freedom to drift.

use crate::canvas::Canvas;

const SHADER: &str = r#"
struct Frame {
    size: vec2<f32>,
    origin: vec2<f32>,
    scale: vec2<f32>,
    tex: vec2<f32>,
};

@group(0) @binding(0) var sheet: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> f: Frame;
@group(0) @binding(3) var prev: texture_2d<f32>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    // Two triangles in pixels, then converted to clip space.
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0),
    );
    let c = corners[i];
    let px = f.origin + c * f.tex * f.scale;
    let clip = vec2(px.x / f.size.x * 2.0 - 1.0, 1.0 - px.y / f.size.y * 2.0);
    var out: VsOut;
    out.pos = vec4(clip, 0.0, 1.0);
    // D3D8's quad is inset by half a pixel and its POINT sampler reads texel
    // centres: the rasterizer computes floor((dx + 0.5)/w * tex - 0.5).
    // Shifting uv by half a texel makes nearest sampling use that same index
    // at any scale, not just 1:1.
    out.uv = c - vec2<f32>(0.5) / f.tex;
    return out;
}

fn byte(v: f32) -> u32 {
    return u32(clamp(v * 255.0 + 0.5, 0.0, 255.0));
}

fn mix_byte(s: f32, d: f32, a: u32, ia: u32) -> f32 {
    return f32((byte(s) * a + byte(d) * ia) / 255u) / 255.0;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let src = textureSample(sheet, samp, in.uv);
    let dst = textureLoad(prev, vec2<i32>(i32(in.pos.x), i32(in.pos.y)), 0);
    let a = byte(src.a);
    let ia = 255u - a;
    // The rasterizer's canvas::blend_pixel is integer source-over with a
    // flooring divide. Hardware ALPHA_BLENDING rounds at the unorm8 store,
    // so blend explicitly against a copy of the target and write the exact
    // byte the CPU produces.
    return vec4<f32>(
        mix_byte(src.r, dst.r, a, ia),
        mix_byte(src.g, dst.g, a, ia),
        mix_byte(src.b, dst.b, a, ia),
        f32((a * 255u + byte(dst.a) * ia) / 255u) / 255.0,
    );
}
"#;

/// A GPU device with the draw pipeline ready.
pub struct GpuRenderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl GpuRenderer {
    /// Create a headless device. Returns None when the platform has no adapter,
    /// which the caller must report rather than treat as success.
    pub async fn new() -> Option<GpuRenderer> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default(), None)
            .await
            .ok()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gmgfx"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gmgfx"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gmgfx"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gmgfx"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Bgra8Unorm,
                    // Blend in the shader with the runner's integer math.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gmgfx"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Some(GpuRenderer {
            device,
            queue,
            pipeline,
            sampler,
        })
    }

    /// Draw one textured quad into `target` and read every pixel back.
    /// `at` is the destination top-left in pixels, `size` the destination size,
    /// and the source texture is sampled whole.
    pub fn draw_quad(
        &self,
        target: &Canvas,
        tex: &[u8],
        tex_size: (u32, u32),
        at: (f32, f32),
        scale: (f32, f32),
    ) -> Vec<u8> {
        let (w, h) = (target.width, target.height);
        let extent = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let color = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &target.pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            extent,
        );
        let sheet = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sheet"),
            size: wgpu::Extent3d {
                width: tex_size.0,
                height: tex_size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &sheet,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            tex,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(tex_size.0 * 4),
                rows_per_image: Some(tex_size.1),
            },
            wgpu::Extent3d {
                width: tex_size.0,
                height: tex_size.1,
                depth_or_array_layers: 1,
            },
        );
        // A copy of the destination is sampled by the fragment shader so the
        // composite uses the rasterizer's integer division, not wgpu's rounded
        // fixed-function blend.
        let prev = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("previous target"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &prev,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &target.pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            extent,
        );
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let sheet_view = sheet.create_view(&wgpu::TextureViewDescriptor::default());
        let prev_view = prev.create_view(&wgpu::TextureViewDescriptor::default());

        let mut uniform = [0u8; 32];
        for (i, v) in [
            w as f32,
            h as f32,
            at.0,
            at.1,
            scale.0,
            scale.1,
            tex_size.0 as f32,
            tex_size.1 as f32,
        ]
        .iter()
        .enumerate()
        {
            uniform[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        let ubo = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&ubo, 0, &uniform);
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gmgfx"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&sheet_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: ubo.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&prev_view),
                },
            ],
        });

        // copy_texture_to_buffer requires a 256-byte row alignment.
        let row = (w * 4).div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row as u64) * (h as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("gmgfx"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gmgfx"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..6, 0..1);
        }
        enc.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &readback,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            extent,
        );
        self.queue.submit([enc.finish()]);
        {
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::Maintain::Wait);
            let padded = slice.get_mapped_range();
            // Strip the row padding directly out of the mapped range: the
            // old `to_vec()` copied the whole padded frame once only to
            // copy it again into the unpadded output.
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                let start = y * row as usize;
                out.extend_from_slice(&padded[start..start + (w * 4) as usize]);
            }
            out
        }
    }
}
