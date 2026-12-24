//! Makes sheets of pictures. A game's sheet (`arcade_sdk::art`) is a shader
//! that describes solid shapes; this follows a few rays a texel into them,
//! once, and keeps what it finds in two textures: the colour of each picture,
//! and which way every part of it faces, how glossy it is and how much of a
//! game's tint it takes. Drawing from a sheet is then one rectangle.

use arcade_sdk::art::{Art, PRELUDE};

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const FACING: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Sheets kept made. A game uses one or two; the library's cards a few more.
const KEPT: usize = 8;
/// The GPU makes a sheet a piece at a time, this many texels square, so that
/// it never keeps the display waiting for long.
const PIECE: u32 = 256;

/// After a sheet's own shader: one triangle pair for each cell, and what each
/// texel of it is.
const MAKER: &str = r#"
struct Placed {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) cell: i32,
}

@vertex
fn place(@builtin(vertex_index) i: u32, @builtin(instance_index) cell: u32) -> Placed {
    let corner = array(vec2f(-1.0, 1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(1.0, -1.0))[i];
    return Placed(vec4f(corner, 0.0, 1.0), corner, i32(cell));
}

struct Made {
    @location(0) color: vec4f,
    @location(1) facing: vec4f,
}

@fragment
fn make_model(i: Placed) -> Made {
    let step = vec2f(abs(dpdx(i.at.x)), abs(dpdy(i.at.y)));
    let shape = max(vec2f(1.0), vec2f(step.y / step.x, step.x / step.y));
    var color = vec4f(0.0);
    var facing = vec4f(0.0);
    for (var s = 0; s < SAMPLES * SAMPLES; s++) {
        let off = (vec2f(f32(s % SAMPLES), f32(s / SAMPLES)) + 0.5) / f32(SAMPLES) - 0.5;
        let eye = vec3f((i.at + off * step) * shape, 2.5);
        let hit = march(i.cell, eye, vec3f(0.0, 0.0, -1.0), 5.0);
        if hit.y < 0.0 {
            continue;
        }
        let p = eye - vec3f(0.0, 0.0, hit.x);
        let n = normal_at(i.cell, p, 0.0015);
        let look = paint(i.cell, hit.y, p, n);
        let open = mix(0.45, 1.0, openness(i.cell, p, n, 0.22));
        color += vec4f(look.color * open, 1.0);
        facing += vec4f(n.xy * 0.5 + 0.5, look.gloss, look.mask);
    }
    return Made(color / f32(SAMPLES * SAMPLES), facing / f32(SAMPLES * SAMPLES));
}

@fragment
fn make_picture(i: Placed) -> Made {
    let step = vec2f(abs(dpdx(i.at.x)), abs(dpdy(i.at.y)));
    let shape = max(vec2f(1.0), vec2f(step.y / step.x, step.x / step.y));
    var color = vec4f(0.0);
    for (var s = 0; s < SAMPLES * SAMPLES; s++) {
        let off = (vec2f(f32(s % SAMPLES), f32(s / SAMPLES)) + 0.5) / f32(SAMPLES) - 0.5;
        let c = picture(i.cell, (i.at + off * step) * shape, step.y / step.x);
        color += vec4f(c.rgb * c.a, c.a);
    }
    return Made(color / f32(SAMPLES * SAMPLES), vec4f(0.0));
}
"#;

/// Halves a texture, for drawing its pictures small without a shimmer.
const HALVER: &str = r#"
@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var smooth_edge: sampler;
struct Placed {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}
@vertex
fn place(@builtin(vertex_index) i: u32) -> Placed {
    let corner = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return Placed(vec4f(corner, 0.0, 1.0), vec2f(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5));
}
@fragment
fn halve(i: Placed) -> @location(0) vec4f {
    return textureSampleLevel(larger, smooth_edge, i.at, 0.0);
}
"#;

struct Sheet {
    key: u64,
    group: wgpu::BindGroup,
    /// When it was last drawn from, counted in frames.
    used: u64,
}

/// The sheets made so far.
pub struct Sheets {
    layout: wgpu::BindGroupLayout,
    halver: wgpu::ShaderModule,
    smooth: wgpu::Sampler,
    made: Vec<Sheet>,
    /// What stands in when nothing is drawn from a sheet: one clear texel.
    blank: wgpu::BindGroup,
    frame: u64,
    /// Rays each way per texel.
    samples: u32,
    /// What is wrong with the last sheet that could not be made.
    wrong: Option<String>,
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn target(device: &wgpu::Device, format: wgpu::TextureFormat, (width, height): (u32, u32), levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sheet"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn level(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() })
}

fn onto(view: &wgpu::TextureView, fresh: bool) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    let load = if fresh { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
    Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, targets: &[Option<wgpu::RenderPassColorAttachment<'_>>]) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("sheet"),
        color_attachments: targets,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn pipeline(device: &wgpu::Device, layout: Option<&wgpu::PipelineLayout>, shader: &wgpu::ShaderModule, fragment: &str, formats: &[wgpu::TextureFormat]) -> wgpu::RenderPipeline {
    let targets: Vec<_> = formats.iter().map(|&format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })).collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sheet"),
        layout,
        vertex: wgpu::VertexState { module: shader, entry_point: Some("place"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(fragment), compilation_options: Default::default(), targets: &targets }),
        multiview_mask: None,
        cache: None,
    })
}

impl Sheets {
    pub fn new(device: &wgpu::Device, smooth: &wgpu::Sampler) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sheet"), entries: &[texture_entry(0), texture_entry(1)] });
        let halver = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("halver"), source: wgpu::ShaderSource::Wgsl(HALVER.into()) });
        let blank = Self::group(device, &layout, &target(device, COLOR, (1, 1), 1), &target(device, FACING, (1, 1), 1));
        Self { layout, halver, smooth: smooth.clone(), made: Vec::new(), blank, frame: 0, samples: 3, wrong: None }
    }

    /// Follows this many rays each way for a texel of any sheet made from now on.
    pub fn set_samples(&mut self, samples: u32) {
        self.samples = samples.max(1);
    }

    /// Why a sheet could not be made, if one could not.
    pub fn wrong(&self) -> Option<&str> {
        self.wrong.as_deref()
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub fn blank(&self) -> &wgpu::BindGroup {
        &self.blank
    }

    fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, color: &wgpu::Texture, facing: &wgpu::Texture) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sheet"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&facing.create_view(&Default::default())) },
            ],
        })
    }

    /// Makes any of these sheets that are not made yet, and forgets the ones
    /// not used for longest. Call it once a frame, before `get`.
    pub fn ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, arts: &[&'static Art]) {
        self.frame += 1;
        for art in arts {
            match self.made.iter_mut().find(|sheet| sheet.key == art.key) {
                Some(sheet) => sheet.used = self.frame,
                None => {
                    let group = self.make(device, queue, art);
                    self.made.push(Sheet { key: art.key, group, used: self.frame });
                }
            }
        }
        if self.made.len() > KEPT {
            self.made.sort_by_key(|sheet| std::cmp::Reverse(sheet.used));
            let now = self.frame;
            let mut n = 0;
            self.made.retain(|sheet| {
                n += 1;
                n <= KEPT || sheet.used == now
            });
        }
    }

    pub fn get(&self, art: &Art) -> &wgpu::BindGroup {
        self.made.iter().find(|sheet| sheet.key == art.key).map_or(&self.blank, |sheet| &sheet.group)
    }

    fn make(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, art: &Art) -> wgpu::BindGroup {
        // The sheet's own lines come last but for ours, and ours are counted,
        // so that a mistake can be pointed to by its line in the sheet.
        let source = format!("const SAMPLES: i32 = {};\n{MAKER}\n{PRELUDE}\n{}", self.samples, art.wgsl);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(art.name), source: wgpu::ShaderSource::Wgsl(source.into()) });
        if pollster::block_on(scope.pop()).is_some() {
            let ours = 2 + MAKER.lines().count() + PRELUDE.lines().count();
            let mut wrong = format!("The pictures of \"{}\" could not be made:", art.name);
            for message in pollster::block_on(shader.get_compilation_info()).messages {
                let line = message.location.map_or(0, |at| (at.line_number as usize).saturating_sub(ours));
                wrong += &format!("\n  line {line}: {}", message.message.trim());
            }
            eprintln!("{wrong}");
            self.wrong = Some(wrong);
            return self.blank.clone();
        }
        let levels = (art.size.0.min(art.size.1).max(1).ilog2() + 1).min(6);
        let (color, facing) = (target(device, COLOR, art.size, levels), target(device, FACING, art.size, levels));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("sheet"), bind_group_layouts: &[], immediate_size: 0 });
        let (color_view, facing_view) = (level(&color, 0), level(&facing, 0));
        let mut fresh = true;
        for (model, maker) in [(true, "make_model"), (false, "make_picture")] {
            if !art.cells.iter().any(|cell| cell.model == model) {
                continue;
            }
            let pipeline = pipeline(device, Some(&layout), &shader, maker, &[COLOR, FACING]);
            for (index, cell) in art.cells.iter().enumerate().filter(|(_, cell)| cell.model == model) {
                for y in (0..cell.h).step_by(PIECE as usize) {
                    for x in (0..cell.w).step_by(PIECE as usize) {
                        let mut encoder = device.create_command_encoder(&Default::default());
                        {
                            let mut pass = pass(&mut encoder, &[onto(&color_view, fresh), onto(&facing_view, fresh)]);
                            pass.set_pipeline(&pipeline);
                            pass.set_viewport(cell.x as f32, cell.y as f32, cell.w as f32, cell.h as f32, 0.0, 1.0);
                            pass.set_scissor_rect(cell.x + x, cell.y + y, PIECE.min(cell.w - x), PIECE.min(cell.h - y));
                            pass.draw(0..6, index as u32..index as u32 + 1);
                        }
                        queue.submit([encoder.finish()]);
                        fresh = false;
                    }
                }
            }
        }
        for (texture, format) in [(&color, COLOR), (&facing, FACING)] {
            self.halve(device, queue, texture, format, levels);
        }
        Self::group(device, &self.layout, &color, &facing)
    }

    /// Fills in a texture's smaller sizes, each from the one before.
    fn halve(&self, device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, format: wgpu::TextureFormat, levels: u32) {
        let pipeline = pipeline(device, None, &self.halver, "halve", &[format]);
        let mut encoder = device.create_command_encoder(&Default::default());
        for to in 1..levels {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("halver"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&level(texture, to - 1)) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.smooth) },
                ],
            });
            let view = level(texture, to);
            let mut pass = pass(&mut encoder, &[onto(&view, true)]);
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}
