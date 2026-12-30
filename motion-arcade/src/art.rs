//! Makes sheets of pictures. A game's sheet (`arcade_sdk::art`) is a shader
//! that describes solid shapes; this follows a few rays a texel into them,
//! once, and keeps what it finds in two textures: the colour of each picture,
//! and which way every part of it faces, how glossy it is and how much of a
//! game's tint it takes. Drawing from a sheet is then one rectangle.
//!
//! Making a sheet can take a second, so the app does it on a thread of its
//! own, a piece at a time, and carries on drawing. Until a sheet is ready its
//! pictures are left out. For pictures of the screen it is made on the spot.
//!
//! macOS may give up on a piece, when the graphics chip is too busy to keep
//! the screen moving, and wgpu then says that the piece was finished (its
//! issue 9545). What it leaves behind is a bright pink square. So every texel
//! drawn is counted, and a sheet that is short of any is made again.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use arcade_sdk::art::{Art, Cell, PRELUDE};

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const FACING: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Sheets kept made. A game uses one or two; the library's cards a few more.
const KEPT: usize = 12;
/// The GPU makes a sheet a piece at a time, this many texels square.
const PIECE: u32 = 256;
/// While the app is drawing, a frame may have to wait for a piece to finish,
/// so they are smaller: this many texels tall and at least as wide, and wider
/// if the GPU still gets through one in about `PIECE_TIME`. Foam takes far
/// more work than sky does. Much smaller pieces would hold frames up less,
/// but mostly wait their turn: a scene then took 5 to 15 seconds to appear,
/// where this takes 1 or 2.
const BAND: u32 = 128;
const PIECE_TIME: Duration = Duration::from_millis(20);
/// How often to try to make a sheet that comes out short of texels.
const TRIES: usize = 3;

/// After a sheet's own shader: one triangle pair for each cell, and what each
/// texel of it is.
const MAKER: &str = r#"
@group(0) @binding(0) var<storage, read_write> texels_drawn: atomic<u32>;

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
    atomicAdd(&texels_drawn, 1u);
    return Made(color / f32(SAMPLES * SAMPLES), facing / f32(SAMPLES * SAMPLES));
}

@fragment
fn make_picture(i: Placed) -> Made {
    let step = vec2f(abs(dpdx(i.at.x)), abs(dpdy(i.at.y)));
    let shape = max(vec2f(1.0), vec2f(step.y / step.x, step.x / step.y));
    var color = vec4f(0.0);
    for (var s = 0; s < FEWER * FEWER; s++) {
        let off = (vec2f(f32(s % FEWER), f32(s / FEWER)) + 0.5) / f32(FEWER) - 0.5;
        let c = picture(i.cell, (i.at + off * step) * shape, step.y / step.x);
        color += vec4f(c.rgb * c.a, c.a);
    }
    atomicAdd(&texels_drawn, 1u);
    return Made(color / f32(FEWER * FEWER), vec4f(0.0));
}
"#;

/// Halves a texture, for drawing its pictures small without a shimmer.
const HALVER: &str = r#"
@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var smooth_edge: sampler;
@group(0) @binding(2) var<storage, read_write> texels_drawn: atomic<u32>;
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
    atomicAdd(&texels_drawn, 1u);
    return textureSampleLevel(larger, smooth_edge, i.at, 0.0);
}
"#;

struct Sheet {
    key: u64,
    group: wgpu::BindGroup,
    /// When it was last drawn from, counted in frames.
    used: u64,
}

/// A copy of what a sheet is made from. The original is in a game's own
/// library, which a thread must not lean on: the game might be closed.
struct Plan {
    name: String,
    kit: String,
    wgsl: String,
    size: (u32, u32),
    cells: Vec<Cell>,
}

impl Plan {
    fn of(art: &Art) -> Self {
        Self { name: art.name.into(), kit: art.kit.into(), wgsl: art.wgsl.into(), size: art.size, cells: art.cells.to_vec() }
    }
}

/// What it takes to make a sheet, on whichever thread.
#[derive(Clone)]
struct Maker {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    halver: wgpu::ShaderModule,
    smooth: wgpu::Sampler,
    /// Rays each way per texel, and one fewer for scenery.
    samples: u32,
    /// Waits for each piece before starting the next, so that the frames
    /// being drawn meanwhile are not kept waiting behind all of them.
    gentle: bool,
    /// Held while a sheet is drawn, so that they are drawn one after another
    /// and a frame never has to wait for a piece of each.
    turn: Arc<Mutex<()>>,
    /// How many pieces to leave undrawn, as if macOS had given up on them.
    #[cfg(test)]
    lose: Arc<std::sync::atomic::AtomicUsize>,
}

/// The sheets made so far.
pub struct Sheets {
    maker: Maker,
    made: Vec<Sheet>,
    /// The sheets being made now, or that could not be.
    making: Vec<(u64, Option<Receiver<Result<wgpu::BindGroup, String>>>)>,
    /// What stands in when nothing is drawn from a sheet: one clear texel.
    blank: wgpu::BindGroup,
    frame: u64,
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
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, smooth: &wgpu::Sampler) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sheet"), entries: &[texture_entry(0), texture_entry(1)] });
        let halver = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("halver"), source: wgpu::ShaderSource::Wgsl(HALVER.into()) });
        let maker = Maker { device: device.clone(), queue: queue.clone(), layout, halver, smooth: smooth.clone(), samples: 3, gentle: false, turn: Arc::default(), #[cfg(test)] lose: Arc::default() };
        let blank = maker.group(&target(device, COLOR, (1, 1), 1), &target(device, FACING, (1, 1), 1));
        Self { maker, made: Vec::new(), making: Vec::new(), blank, frame: 0, wrong: None }
    }

    /// From now on, makes sheets on a thread while drawing goes on.
    pub fn make_behind(&mut self) {
        self.maker.gentle = true;
    }

    /// Follows this many rays each way for a texel of any sheet made from now on.
    pub fn set_samples(&mut self, samples: u32) {
        self.maker.samples = samples.max(1);
    }

    /// Leaves this many pieces undrawn, from the next sheet on.
    #[cfg(test)]
    pub fn lose_pieces(&mut self, pieces: usize) {
        self.maker.lose.store(pieces, Ordering::Release);
    }

    /// Why a sheet could not be made, if one could not.
    pub fn wrong(&self) -> Option<&str> {
        self.wrong.as_deref()
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.maker.layout
    }

    pub fn blank(&self) -> &wgpu::BindGroup {
        &self.blank
    }

    /// Sees to any of these sheets that are not made yet, and forgets the
    /// ones not used for longest. Call it once a frame, before `get`.
    pub fn ready(&mut self, arts: &[&'static Art]) {
        self.frame += 1;
        // Take in whatever the threads have finished.
        for at in (0..self.making.len()).rev() {
            let (key, Some(work)) = &self.making[at] else { continue };
            let (key, done) = (*key, work.try_recv());
            match done {
                Ok(Ok(group)) => {
                    self.made.push(Sheet { key, group, used: self.frame });
                    self.making.swap_remove(at);
                }
                Ok(Err(wrong)) => self.give_up(at, wrong),
                Err(TryRecvError::Disconnected) => self.give_up(at, "The thread making a sheet of pictures stopped.".into()),
                Err(TryRecvError::Empty) => {}
            }
        }
        for &art in arts {
            if let Some(sheet) = self.made.iter_mut().find(|sheet| sheet.key == art.key) {
                sheet.used = self.frame;
            } else if !self.making.iter().any(|(key, _)| *key == art.key) {
                if self.maker.gentle {
                    let (maker, plan, (send, receive)) = (self.maker.clone(), Plan::of(art), channel());
                    std::thread::spawn(move || {
                        // Nobody is left to tell once the app is closing.
                        let _ = send.send(maker.make(&plan));
                    });
                    self.making.push((art.key, Some(receive)));
                } else {
                    match self.maker.make(&Plan::of(art)) {
                        Ok(group) => self.made.push(Sheet { key: art.key, group, used: self.frame }),
                        Err(wrong) => {
                            self.making.push((art.key, None));
                            self.give_up(self.making.len() - 1, wrong);
                        }
                    }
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

    /// Remembers that a sheet cannot be made, so as not to try every frame.
    fn give_up(&mut self, at: usize, wrong: String) {
        eprintln!("{wrong}");
        self.making[at].1 = None;
        self.wrong = Some(wrong);
    }

    pub fn get(&self, art: &Art) -> &wgpu::BindGroup {
        self.made.iter().find(|sheet| sheet.key == art.key).map_or(&self.blank, |sheet| &sheet.group)
    }
}

/// How wide to make the next piece, when one this wide took this long.
fn next_width(wide: u32, took: Duration) -> u32 {
    let k = (PIECE_TIME.as_secs_f32() / took.as_secs_f32().max(0.0001)).clamp(0.3, 1.5);
    ((wide as f32 * k) as u32).clamp(BAND, 1024)
}

impl Maker {
    fn group(&self, color: &wgpu::Texture, facing: &wgpu::Texture) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sheet"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&facing.create_view(&Default::default())) },
            ],
        })
    }

    /// Hands a piece of work to the GPU, and if there is no hurry waits for
    /// it. It asks now and then instead of blocking, which would hold up the
    /// thread that draws.
    fn submit(&self, encoder: wgpu::CommandEncoder) {
        self.queue.submit([encoder.finish()]);
        if !self.gentle {
            return;
        }
        let done = Arc::new(AtomicBool::new(false));
        let told = done.clone();
        self.queue.on_submitted_work_done(move || told.store(true, Ordering::Release));
        while !done.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
            if self.device.poll(wgpu::PollType::Poll).is_err() {
                return;
            }
        }
    }

    fn make(&self, art: &Plan) -> Result<wgpu::BindGroup, String> {
        let device = &self.device;
        // The sheet's own lines come last but for ours, and ours are counted,
        // so that a mistake can be pointed to by its line in the sheet.
        let (samples, fewer) = (self.samples, self.samples.max(2) - 1);
        let source = format!("const SAMPLES: i32 = {samples}; const FEWER: i32 = {fewer};\n{MAKER}\n{PRELUDE}\n{}\n{}", art.kit, art.wgsl);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(&art.name), source: wgpu::ShaderSource::Wgsl(source.into()) });
        if pollster::block_on(scope.pop()).is_some() {
            let ours = 2 + MAKER.lines().count() + PRELUDE.lines().count() + art.kit.lines().count().max(1);
            let mut wrong = format!("The pictures of \"{}\" could not be made:", art.name);
            for message in pollster::block_on(shader.get_compilation_info()).messages {
                let line = message.location.map_or(0, |at| (at.line_number as usize).saturating_sub(ours));
                wrong += &format!("\n  line {line}: {}", message.message.trim());
            }
            return Err(wrong);
        }
        let counted = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texels drawn"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("sheet"), bind_group_layouts: &[Some(&counted)], immediate_size: 0 });
        let has = |model| art.cells.iter().any(|cell| cell.model == model);
        let pipeline = |maker| pipeline(device, Some(&layout), &shader, maker, &[COLOR, FACING]);
        let pipelines = [(true, "make_model"), (false, "make_picture")].map(|(model, maker)| (model, has(model).then(|| pipeline(maker))));
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        for _ in 0..TRIES {
            if let Some(group) = self.draw(art, &counted, &pipelines) {
                return Ok(group);
            }
            eprintln!("Part of the pictures of \"{}\" was lost on its way through the graphics chip. Making them again.", art.name);
        }
        Err(format!("The pictures of \"{}\" could not be made: the graphics chip lost part of them {TRIES} times.", art.name))
    }

    /// Draws a sheet, or returns `None` if any texel of it was not drawn.
    fn draw(&self, art: &Plan, counted: &wgpu::BindGroupLayout, pipelines: &[(bool, Option<wgpu::RenderPipeline>); 2]) -> Option<wgpu::BindGroup> {
        let device = &self.device;
        let count = device.create_buffer(&wgpu::BufferDescriptor { label: Some("texels drawn"), size: 4, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let counting = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texels drawn"),
            layout: counted,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: count.as_entire_binding() }],
        });
        let mut due = art.cells.iter().map(|cell| cell.w * cell.h).sum::<u32>();
        let levels = (art.size.0.min(art.size.1).max(1).ilog2() + 1).min(6);
        let (color, facing) = (target(device, COLOR, art.size, levels), target(device, FACING, art.size, levels));
        let (color_view, facing_view) = (level(&color, 0), level(&facing, 0));
        let mut fresh = true;
        for (model, pipeline) in pipelines {
            let Some(pipeline) = pipeline else { continue };
            let (tall, mut wide) = if self.gentle { (BAND, BAND) } else { (PIECE, PIECE) };
            for (index, cell) in art.cells.iter().enumerate().filter(|(_, cell)| cell.model == *model) {
                for y in (0..cell.h).step_by(tall as usize) {
                    let mut x = 0;
                    while x < cell.w {
                        let across = wide.min(cell.w - x);
                        let mut encoder = device.create_command_encoder(&Default::default());
                        {
                            let mut pass = pass(&mut encoder, &[onto(&color_view, fresh), onto(&facing_view, fresh)]);
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, &counting, &[]);
                            pass.set_viewport(cell.x as f32, cell.y as f32, cell.w as f32, cell.h as f32, 0.0, 1.0);
                            pass.set_scissor_rect(cell.x + x, cell.y + y, across, tall.min(cell.h - y));
                            if !self.loses_this() {
                                pass.draw(0..6, index as u32..index as u32 + 1);
                            }
                        }
                        let start = Instant::now();
                        self.submit(encoder);
                        if self.gentle {
                            wide = next_width(across, start.elapsed());
                        }
                        fresh = false;
                        x += across;
                    }
                }
            }
        }
        for (texture, format) in [(&color, COLOR), (&facing, FACING)] {
            due += self.halve(texture, format, levels, &count);
        }
        (self.read(&count) == Some(due)).then(|| self.group(&color, &facing))
    }

    /// Whether to leave the next piece undrawn, which only a test asks for.
    fn loses_this(&self) -> bool {
        #[cfg(test)]
        return self.lose.fetch_update(Ordering::AcqRel, Ordering::Acquire, |left| left.checked_sub(1)).is_ok();
        #[cfg(not(test))]
        false
    }

    /// The number in a buffer, once all the work handed over before is done.
    fn read(&self, count: &wgpu::Buffer) -> Option<u32> {
        let copy = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("texels drawn"), size: 4, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(count, 0, &copy, 0, 4);
        self.submit(encoder);
        let (send, receive) = channel();
        copy.map_async(wgpu::MapMode::Read, .., move |done| {
            // Nobody is left to tell once this has given up waiting.
            let _ = send.send(done.is_ok());
        });
        let mapped = loop {
            // As in `submit`: the thread that draws must not be held up.
            let poll = if self.gentle { wgpu::PollType::Poll } else { wgpu::PollType::wait_indefinitely() };
            self.device.poll(poll).ok()?;
            match receive.try_recv() {
                Ok(mapped) => break mapped,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(1)),
                Err(TryRecvError::Disconnected) => return None,
            }
        };
        if !mapped {
            return None;
        }
        let bytes = copy.get_mapped_range(..).ok()?;
        Some(u32::from_ne_bytes(bytes[..4].try_into().ok()?))
    }

    /// Fills in a texture's smaller sizes, each from the one before. Returns
    /// how many texels that should add to `count`.
    fn halve(&self, texture: &wgpu::Texture, format: wgpu::TextureFormat, levels: u32, count: &wgpu::Buffer) -> u32 {
        let device = &self.device;
        let pipeline = pipeline(device, None, &self.halver, "halve", &[format]);
        let mut encoder = device.create_command_encoder(&Default::default());
        for to in 1..levels {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("halver"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&level(texture, to - 1)) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.smooth) },
                    wgpu::BindGroupEntry { binding: 2, resource: count.as_entire_binding() },
                ],
            });
            let view = level(texture, to);
            let mut pass = pass(&mut encoder, &[onto(&view, true)]);
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.submit(encoder);
        (1..levels).map(|to| (texture.width() >> to).max(1) * (texture.height() >> to).max(1)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::{BAND, PIECE_TIME, next_width};
    use crate::render::Renderer;
    use arcade_sdk::art::{Art, Cell};
    use arcade_sdk::{Shapes, rgb};
    use std::time::{Duration, Instant};

    static SQUARE: Art = Art::new(
        "square",
        "fn map(cell: i32, p: vec3f) -> vec2f { return vec2f(block(p, vec3f(0.8), 0.0), 1.0); }
         fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint { return plain(vec3f(1.0), 0.0); }
         fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f { return vec4f(1.0, 0.0, 0.0, 1.0); }",
        (64, 32),
        &[Cell::model(0, 0, 32, 32), Cell::picture(32, 0, 32, 32)],
    );
    static BROKEN: Art = Art::new("broken", "fn map(", (32, 32), &[Cell::model(0, 0, 32, 32)]);

    fn middle(renderer: &mut Renderer, art: &'static Art, cell: usize) -> [u8; 4] {
        let mut g = Shapes::new(64.0, 64.0);
        g.rect(0.0, 0.0, 64.0, 64.0, rgb(0x0000FF, 1.0));
        g.sprite(art, cell, 32.0, 32.0, 20.0, 20.0, 0.0, [1.0; 4]);
        let pixels = renderer.draw_offscreen(&g).unwrap();
        pixels[(32 * 64 + 32) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn a_sheet_made_behind_the_drawing_shows_once_it_is_ready() {
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        // On the spot, for a picture of the screen.
        assert_eq!(middle(&mut renderer, &SQUARE, 1), [255, 0, 0, 255]);
        // On a thread, as in the app: left out at first, and then there.
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        renderer.make_sheets_behind();
        assert_eq!(middle(&mut renderer, &SQUARE, 1), [0, 0, 255, 255]);
        let start = Instant::now();
        while middle(&mut renderer, &SQUARE, 1) != [255, 0, 0, 255] {
            assert!(start.elapsed() < Duration::from_secs(20), "the sheet was never ready");
            std::thread::sleep(Duration::from_millis(5));
        }
        let lit = middle(&mut renderer, &SQUARE, 0);
        assert!(lit[0] > 60, "{lit:?}");
    }

    #[test]
    fn a_picture_shows_nothing_of_the_one_beside_it_on_its_sheet() {
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        for half in [2.5, 6.0, 20.0, 31.0] {
            let mut g = Shapes::new(64.0, 64.0);
            g.sprite(&SQUARE, 0, 32.3, 32.3, half, half, 0.0, [1.0; 4]);
            // The square is white and its neighbour is red.
            for p in renderer.draw_offscreen(&g).unwrap().chunks_exact(4) {
                assert!(p[0] <= p[1].saturating_add(24), "{p:?} at {half}");
            }
        }
    }

    #[test]
    fn a_piece_that_took_too_long_is_followed_by_a_narrower_one() {
        assert!(next_width(800, PIECE_TIME * 2) <= 400);
        assert!(next_width(400, PIECE_TIME / 4) > 400);
        assert_eq!(next_width(BAND, PIECE_TIME * 100), BAND);
        // Even the narrowest can grow again.
        assert!(next_width(BAND, Duration::ZERO) > BAND);
    }

    #[test]
    fn a_sheet_that_loses_a_piece_is_made_again() {
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        renderer.lose_pieces(1);
        assert_eq!(middle(&mut renderer, &SQUARE, 1), [255, 0, 0, 255]);
        assert!(middle(&mut renderer, &SQUARE, 0)[0] > 60);
        assert!(renderer.wrong_sheet().is_none());
        // On a thread as well.
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        renderer.make_sheets_behind();
        renderer.lose_pieces(1);
        let start = Instant::now();
        while middle(&mut renderer, &SQUARE, 0)[0] <= 60 {
            assert!(start.elapsed() < Duration::from_secs(20), "the sheet was never ready");
            std::thread::sleep(Duration::from_millis(5));
        }
        // If it goes on losing them, that is said and the sheet left out.
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        renderer.lose_pieces(1000);
        assert_eq!(middle(&mut renderer, &SQUARE, 1), [0, 0, 255, 255]);
        assert!(renderer.wrong_sheet().is_some_and(|wrong| wrong.contains("square")));
    }

    #[test]
    fn a_sheet_with_a_mistake_in_it_is_reported_and_left_out() {
        let mut renderer = Renderer::offscreen(64, 64).unwrap();
        assert_eq!(middle(&mut renderer, &BROKEN, 0), [0, 0, 255, 255]);
        assert!(renderer.wrong_sheet().is_some_and(|wrong| wrong.contains("broken")));
        assert_eq!(middle(&mut renderer, &BROKEN, 0), [0, 0, 255, 255]);
    }
}
