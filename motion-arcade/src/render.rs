//! wgpu renderer: a mirrored camera layer, flat shapes and a built-in bitmap font.
//!
//! Everything a game draws is a rectangle or an ellipse, optionally rotated and
//! optionally cut by up to two straight lines. That is enough for flat fruit,
//! sliced halves, ribbons and the HUD, with no textures to load.

use std::sync::Arc;

use winit::window::Window;

use arcade_sdk::{Shapes, Vertex};

use crate::capture::CamFrame;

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

// A round piece of the camera picture: clip_a is its centre and radius on
// screen, in pixels.
@fragment
fn fs_patch(i: VOut) -> @location(0) vec4f {
    let c = textureSample(cam_tex, cam_smp, i.uv);
    let d = distance(i.clip.xy, i.clip_a.xy);
    let a = 1.0 - smoothstep(i.clip_a.z - 1.5, i.clip_a.z, d);
    return vec4f(c.rgb * i.color.rgb, a);
}
"#;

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
    /// Draws round pieces of the camera picture among the shapes.
    patch_pipeline: wgpu::RenderPipeline,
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
        let patch_pipeline = pipeline("camera pieces", &cam_pipeline_layout, "fs_patch", wgpu::BlendState::ALPHA_BLENDING);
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
            patch_pipeline,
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

    fn encode(&self, view: &wgpu::TextureView, camera: Option<(CamRect, Option<f32>)>, shapes: &Shapes) -> wgpu::CommandEncoder {
        let (w, h) = self.size();
        // With no camera picture there is no layer, and no pieces of it.
        let camera = camera.filter(|_| self.cam.is_some());
        let layer = camera.and_then(|(_, brightness)| brightness);

        // The camera quad goes first in the buffer; u runs right to left to mirror it.
        let rect = camera.map_or(CamRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, |(rect, _)| rect);
        let mut all = Shapes::new(w, h);
        all.camera_quad(rect.x, rect.y, rect.w, rect.h, layer.unwrap_or(0.0));
        all.append(shapes, MAX_VERTS);
        all.place_patches(rect.x, rect.y, rect.w, rect.h);
        self.queue.write_buffer(&self.vertex_buffer, 0, all.bytes());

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
            if layer.is_some() {
                pass.set_pipeline(&self.cam_pipeline);
                pass.set_bind_group(0, &self.cam.as_ref().unwrap().1, &[]);
                pass.draw(0..CAM_VERTS, 0..1);
            }
            // The shapes in order, stopping at each piece of camera picture
            // to draw it from the camera's texture. With no camera picture
            // the pieces are left out, and whatever was drawn under them shows.
            let mut at = CAM_VERTS;
            for &patch in all.patches() {
                let patch = patch as u32;
                if patch > at {
                    pass.set_pipeline(&self.shape_pipeline);
                    pass.draw(at..patch, 0..1);
                }
                if camera.is_some() {
                    pass.set_pipeline(&self.patch_pipeline);
                    pass.set_bind_group(0, &self.cam.as_ref().unwrap().1, &[]);
                    pass.draw(patch..patch + 6, 0..1);
                }
                at = patch + 6;
            }
            if (all.len() as u32) > at {
                pass.set_pipeline(&self.shape_pipeline);
                pass.draw(at..all.len() as u32, 0..1);
            }
        }
        encoder
    }

    /// Draws the camera layer, then the shapes, and presents. `camera` is
    /// where the camera picture lies on screen, if there is one to draw from,
    /// and how bright to draw the whole of it behind the shapes, if at all.
    pub fn draw(&mut self, frame: wgpu::SurfaceTexture, camera: Option<(CamRect, Option<f32>)>, shapes: &Shapes) {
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

