//! wgpu renderer: a mirrored camera layer, flat shapes and a built-in bitmap font.
//!
//! Everything a game draws is a rectangle or an ellipse, optionally rotated and
//! optionally cut by up to two straight lines. That is enough for flat fruit,
//! sliced halves, ribbons and the HUD, with no textures to load.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use winit::window::Window;

use crate::capture::CamFrame;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// Two clip lines, each (nx, ny, d): a pixel p is kept where n.p + d >= 0.
    clip_a: [f32; 3],
    clip_b: [f32; 3],
}

const NO_CLIP: [f32; 3] = [0.0, 0.0, 1.0e6];
const MAX_VERTS: usize = 160_000;
const CAM_VERTS: u32 = 6;

const SHADER: &str = r#"
struct VIn {
    @location(0) pos: vec2f,
    @location(1) uv: vec2f,
    @location(2) color: vec4f,
    @location(3) clip_a: vec3f,
    @location(4) clip_b: vec3f,
}
struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) clip_a: vec3f,
    @location(3) @interpolate(flat) clip_b: vec3f,
}

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    o.clip = vec4f(v.pos, 0.0, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.clip_a = v.clip_a;
    o.clip_b = v.clip_b;
    return o;
}

// Rectangles pass uv = 0. Ellipses pass uv in -1..1 and are cut to a disc.
@fragment
fn fs_shape(i: VOut) -> @location(0) vec4f {
    let d = length(i.uv);
    let aa = max(fwidth(d), 0.0001);
    var a = 1.0 - smoothstep(1.0 - aa, 1.0, d);
    let p = i.clip.xy;
    a *= clamp(dot(i.clip_a.xy, p) + i.clip_a.z + 0.5, 0.0, 1.0);
    a *= clamp(dot(i.clip_b.xy, p) + i.clip_b.z + 0.5, 0.0, 1.0);
    return vec4f(i.color.rgb, i.color.a * a);
}

@group(0) @binding(0) var cam_tex: texture_2d<f32>;
@group(0) @binding(1) var cam_smp: sampler;

@fragment
fn fs_cam(i: VOut) -> @location(0) vec4f {
    let c = textureSample(cam_tex, cam_smp, i.uv);
    return vec4f(c.rgb * i.color.rgb, 1.0);
}
"#;

/// An sRGB hex colour as linear RGBA.
pub fn rgb(hex: u32, alpha: f32) -> [f32; 4] {
    let channel = |shift: u32| {
        let c = ((hex >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    [channel(16), channel(8), channel(0), alpha]
}

/// Where the mirrored camera image sits on screen, in pixels. The image fills
/// the screen and is cropped where the aspect ratios differ.
#[derive(Clone, Copy)]
pub struct CamRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl CamRect {
    pub fn fill(screen_w: f32, screen_h: f32, cam_aspect: f32) -> Self {
        let scale = (screen_w / cam_aspect).max(screen_h);
        let (w, h) = (cam_aspect * scale, scale);
        Self { x: (screen_w - w) / 2.0, y: (screen_h - h) / 2.0, w, h }
    }

    /// A Vision point (0..1, origin bottom-left, unmirrored) to mirrored screen pixels.
    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + (1.0 - x) * self.w, self.y + (1.0 - y) * self.h)
    }
}

/// Collects one frame's shapes. Coordinates are screen pixels, origin top-left.
pub struct Shapes {
    verts: Vec<Vertex>,
    pub w: f32,
    pub h: f32,
    clip_a: [f32; 3],
    clip_b: [f32; 3],
}

impl Shapes {
    pub fn new(w: f32, h: f32) -> Self {
        Self { verts: Vec::with_capacity(16384), w, h, clip_a: NO_CLIP, clip_b: NO_CLIP }
    }

    /// One design unit in pixels. The mockups are drawn 900 px tall.
    pub fn unit(&self) -> f32 {
        self.h / 900.0
    }

    /// Keeps only what lies on the `(nx, ny)` side of the line through `(x, y)`.
    /// `slot` 0 and 1 are independent; both apply until cleared.
    pub fn set_clip(&mut self, slot: usize, x: f32, y: f32, nx: f32, ny: f32) {
        let line = [nx, ny, -(nx * x + ny * y)];
        if slot == 0 { self.clip_a = line } else { self.clip_b = line }
    }

    pub fn clear_clip(&mut self, slot: usize) {
        if slot == 0 { self.clip_a = NO_CLIP } else { self.clip_b = NO_CLIP }
    }

    fn ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [x / self.w * 2.0 - 1.0, 1.0 - y / self.h * 2.0]
    }

    /// A box centred on `(cx, cy)` with half-sizes `(hw, hh)`, turned by `rot` radians.
    fn oriented(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, uv: [[f32; 2]; 4], color: [f32; 4]) {
        let (sin, cos) = rot.sin_cos();
        let corner = |dx: f32, dy: f32| self.ndc(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
        let corners = [corner(-hw, -hh), corner(hw, -hh), corner(-hw, hh), corner(hw, hh)];
        for i in [0, 1, 2, 2, 1, 3] {
            self.verts.push(Vertex {
                pos: corners[i],
                uv: uv[i],
                color,
                clip_a: self.clip_a,
                clip_b: self.clip_b,
            });
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.oriented(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, 0.0, [[0.0; 2]; 4], color);
    }

    /// A rectangle given by its centre and half-sizes, turned by `rot` radians.
    pub fn bar(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, color: [f32; 4]) {
        self.oriented(cx, cy, hw, hh, rot, [[0.0; 2]; 4], color);
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, color: [f32; 4]) {
        let uv = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        self.oriented(cx, cy, rx, ry, rot, uv, color);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: [f32; 4]) {
        self.ellipse(cx, cy, r, r, 0.0, color);
    }

    /// A straight stroke with round ends.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: [f32; 4]) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = dx.hypot(dy);
        if len > 0.01 {
            self.bar((x0 + x1) / 2.0, (y0 + y1) / 2.0, len / 2.0, width / 2.0, dy.atan2(dx), color);
        }
        self.circle(x1, y1, width / 2.0, color);
    }

    /// Part of a ring, from the top clockwise. `fraction` 1.0 is the whole ring.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, fraction: f32, color: [f32; 4]) {
        let steps = (48.0 * fraction.clamp(0.0, 1.0)).ceil() as usize;
        let point = |i: usize| {
            let a = (i as f32 / 48.0).min(fraction) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for i in 0..steps {
            let (a, b) = (point(i), point(i + 1));
            self.line(a.0, a.1, b.0, b.1, width, color);
        }
    }

    /// A rectangle with round corners. The pieces do not overlap, so it can be see-through.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: [f32; 4]) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let saved = (self.clip_a, self.clip_b);
        self.rect(x + r, y, w - 2.0 * r, h, color);
        self.rect(x, y + r, r, h - 2.0 * r, color);
        self.rect(x + w - r, y + r, r, h - 2.0 * r, color);
        for (cx, nx) in [(x + r, -1.0), (x + w - r, 1.0)] {
            for (cy, ny) in [(y + r, -1.0), (y + h - r, 1.0)] {
                // Keep only the outer quarter of each corner circle.
                self.set_clip(0, cx, cy, nx, 0.0);
                self.set_clip(1, cx, cy, 0.0, ny);
                self.circle(cx, cy, r, color);
            }
        }
        (self.clip_a, self.clip_b) = saved;
    }

    pub fn text_width(px: f32, text: &str) -> f32 {
        (text.chars().count() as f32 * 6.0 - 1.0).max(0.0) * px
    }

    /// Draws text in the built-in 5x7 font. `px` is the size of one font pixel.
    pub fn text(&mut self, x: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        let mut pen = x;
        for ch in text.chars() {
            let rows = glyph(ch.to_ascii_uppercase());
            for (row, bits) in rows.iter().enumerate() {
                // Merge each horizontal run of lit pixels into one rectangle.
                let mut col = 0;
                while col < 5 {
                    if bits & (0b10000 >> col) == 0 {
                        col += 1;
                        continue;
                    }
                    let start = col;
                    while col < 5 && bits & (0b10000 >> col) != 0 {
                        col += 1;
                    }
                    self.rect(pen + start as f32 * px, y + row as f32 * px, (col - start) as f32 * px, px, color);
                }
            }
            pen += 6.0 * px;
        }
    }

    /// Text centred on `cx`; `y` is its top.
    pub fn text_centered(&mut self, cx: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(cx - Self::text_width(px, text) / 2.0, y, px, text, color);
    }

    /// Text ending at `right`; `y` is its top.
    pub fn text_right(&mut self, right: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(right - Self::text_width(px, text), y, px, text, color);
    }
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The window's surface. `None` when drawing offscreen for screenshots.
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    offscreen: Option<wgpu::Texture>,
    width: u32,
    height: u32,
    shape_pipeline: wgpu::RenderPipeline,
    cam_pipeline: wgpu::RenderPipeline,
    cam_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    vertex_buffer: wgpu::Buffer,
    cam: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Renderer {
    /// Renders to a window, FIFO with up to `frame_latency` frames queued.
    pub fn new(window: Arc<Window>, frame_latency: u32) -> Result<Self, String> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|e| e.to_string())?;

        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("The GPU cannot present to this window.")?;
        config.present_mode = wgpu::PresentMode::Fifo;
        // The M0 spike found that 1 caps a fullscreen 120 Hz display at 40 fps.
        config.desired_maximum_frame_latency = frame_latency;
        surface.configure(&device, &config);

        let mut renderer = Self::build(device, queue, config.format, config.width, config.height);
        renderer.surface = Some((surface, config));
        Ok(renderer)
    }

    /// Renders to a texture of the given size, to be read back with `draw_offscreen`.
    pub fn offscreen(width: u32, height: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|e| e.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|e| e.to_string())?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OFFSCREEN_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut renderer = Self::build(device, queue, OFFSCREEN_FORMAT, width, height);
        renderer.offscreen = Some(texture);
        Ok(renderer)
    }

    fn build(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("arcade"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x3, 4 => Float32x3
            ],
        };
        let cam_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera"),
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
            ],
        });
        let cam_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("camera"),
            bind_group_layouts: &[Some(&cam_layout)],
            immediate_size: 0,
        });
        let shape_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shapes"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = |label, layout, fragment, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let cam_pipeline = pipeline("camera", &cam_pipeline_layout, "fs_cam", wgpu::BlendState::REPLACE);
        let shape_pipeline =
            pipeline("shapes", &shape_pipeline_layout, "fs_shape", wgpu::BlendState::ALPHA_BLENDING);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("camera"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vertices"),
            size: (MAX_VERTS * size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            device,
            queue,
            surface: None,
            offscreen: None,
            width,
            height,
            shape_pipeline,
            cam_pipeline,
            cam_layout,
            sampler,
            vertex_buffer,
            cam: None,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width as f32, self.height as f32)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if let Some((surface, config)) = self.surface.as_mut().filter(|_| width > 0 && height > 0) {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
            self.width = width;
            self.height = height;
        }
    }

    /// Waits for the next drawable. With FIFO this is what paces the loop to the
    /// display, so read input *after* it returns.
    pub fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        let (surface, config) = self.surface.as_ref()?;
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, config);
                None
            }
            _ => None,
        }
    }

    pub fn upload_camera(&mut self, frame: &CamFrame) {
        let size = wgpu::Extent3d { width: frame.width, height: frame.height, depth_or_array_layers: 1 };
        if self.cam.as_ref().is_none_or(|(texture, _)| texture.size() != size) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("camera"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camera"),
                layout: &self.cam_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.cam = Some((texture, bind_group));
        }
        let (texture, _) = self.cam.as_ref().unwrap();
        self.queue.write_texture(
            texture.as_image_copy(),
            &frame.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.stride),
                rows_per_image: Some(frame.height),
            },
            size,
        );
    }

    fn encode(&self, view: &wgpu::TextureView, camera: Option<(CamRect, f32)>, shapes: &Shapes) -> wgpu::CommandEncoder {
        let (w, h) = self.size();
        let camera = camera.filter(|_| self.cam.is_some());

        // The camera quad goes first in the buffer; u runs right to left to mirror it.
        let (rect, brightness) = camera.unwrap_or((CamRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, 0.0));
        let mut all = Shapes::new(w, h);
        all.oriented(
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            rect.w / 2.0,
            rect.h / 2.0,
            0.0,
            [[1.0, 0.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [brightness, brightness, brightness, 1.0],
        );
        let room = MAX_VERTS - all.verts.len();
        all.verts.extend_from_slice(&shapes.verts[..shapes.verts.len().min(room)]);
        self.queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&all.verts));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.012, g: 0.014, b: 0.02, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            if camera.is_some() {
                pass.set_pipeline(&self.cam_pipeline);
                pass.set_bind_group(0, &self.cam.as_ref().unwrap().1, &[]);
                pass.draw(0..CAM_VERTS, 0..1);
            }
            pass.set_pipeline(&self.shape_pipeline);
            pass.draw(CAM_VERTS..all.verts.len() as u32, 0..1);
        }
        encoder
    }

    /// Draws the camera layer (if `camera` gives its rectangle and brightness),
    /// then the shapes, and presents.
    pub fn draw(&mut self, frame: wgpu::SurfaceTexture, camera: Option<(CamRect, f32)>, shapes: &Shapes) {
        let view = frame.texture.create_view(&Default::default());
        let encoder = self.encode(&view, camera, shapes);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }

    /// Draws the shapes to the offscreen texture and returns its pixels as
    /// RGBA rows, top row first.
    pub fn draw_offscreen(&mut self, shapes: &Shapes) -> Result<Vec<u8>, String> {
        let texture = self.offscreen.as_ref().ok_or("This renderer draws to a window.")?;
        let view = texture.create_view(&Default::default());
        let mut encoder = self.encode(&view, None, shapes);

        // Rows in the copy must be padded to a multiple of 256 bytes.
        let row = self.width as usize * 4;
        let padded = row.div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * self.height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(self.height),
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let mapped = buffer.get_mapped_range(..).map_err(|e| e.to_string())?;
        let mut pixels = Vec::with_capacity(row * self.height as usize);
        for line in mapped.chunks(padded) {
            pixels.extend_from_slice(&line[..row]);
        }
        Ok(pixels)
    }
}

/// A 5x7 bitmap font: seven rows per glyph, five bits per row.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        ',' => [0, 0, 0, 0, 0b01100, 0b00100, 0b01000],
        ':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        '+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        '=' => [0, 0, 0b11111, 0, 0b11111, 0, 0],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '%' => [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        _ => [0; 7],
    }
}
