//! wgpu renderer: a mirrored camera layer, with a game's shapes over it.
//!
//! Everything a game draws is a rectangle; `shapes.wgsl` decides what each one
//! looks like, from a flat box to a lit ball or a letter. Three textures are
//! made when the app starts or a game first needs them, and none is loaded
//! from a file: the letters (`lettering`), a pattern of roughness (`noise`)
//! and each game's sheets of pictures (`art`).

use std::sync::Arc;

use winit::window::Window;

use arcade_sdk::{Shapes, Vertex};

use crate::art::Sheets;
use crate::capture::CamFrame;
use crate::{lettering, noise};

const MAX_VERTS: usize = 160_000;
const CAM_VERTS: u32 = 6;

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
    /// The letters and the noise, which every shape can use.
    patterns: wgpu::BindGroup,
    letters: wgpu::Texture,
    others: lettering::Others,
    sheets: Sheets,
    vertex_buffer: wgpu::Buffer,
    cam: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Renderer {
    /// Renders to a window, FIFO with up to `frame_latency` frames queued.
    pub fn new(window: Arc<Window>, frame_latency: u32) -> Result<Self, String> {
        // On iOS the inner size leaves out what the camera and the home bar cover.
        let size = if cfg!(target_os = "ios") { window.outer_size() } else { window.inner_size() };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                // The usual limits, or the GPU's own where it has less. The iOS
                // simulator's has, in places where the app needs less still.
                required_limits: wgpu::Limits::default().or_worse_values_from(&adapter.limits()),
                ..Default::default()
            }))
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
        renderer.make_sheets_behind();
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
        let module = |label, source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) })
        };
        let shape_shader = module("shapes", include_str!("shapes.wgsl"));
        let cam_shader = module("camera", include_str!("camera.wgsl"));
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4, 4 => Float32x3, 5 => Float32x3,
                6 => Float32, 7 => Float32x4, 8 => Float32x4
            ],
        };
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let cam_layout = layout("camera", &[texture_entry(0), sampler_entry(1)]);
        let pattern_layout = layout("patterns", &[texture_entry(0), texture_entry(1), sampler_entry(2), sampler_entry(3)]);

        let linear = wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        };
        let sampler = device.create_sampler(&linear);
        // For ground that runs away from you, which is squashed one way only.
        let repeating = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeating"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            anisotropy_clamp: 8,
            ..linear
        });
        let letters = Self::texture(&device, &queue, "letters", wgpu::TextureFormat::R8Unorm, (lettering::WIDTH, lettering::HEIGHT), vec![lettering::texture()]);
        let roughness = Self::texture(&device, &queue, "noise", wgpu::TextureFormat::Rgba8Unorm, (noise::SIZE, noise::SIZE), noise::levels());
        let patterns = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("patterns"),
            layout: &pattern_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&letters.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&roughness.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&repeating) },
            ],
        });
        let sheets = Sheets::new(&device, &queue, &sampler);

        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 })
        };
        let cam_pipeline_layout = pipeline_layout("camera", &[Some(&cam_layout)]);
        let shape_pipeline_layout = pipeline_layout("shapes", &[Some(&pattern_layout), Some(sheets.layout())]);
        let pipeline = |label, layout, module, fragment, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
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
        // The shaders multiply colours by how solid they are themselves.
        let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let cam_pipeline = pipeline("camera", &cam_pipeline_layout, &cam_shader, "fs_whole", wgpu::BlendState::REPLACE);
        let patch_pipeline = pipeline("camera pieces", &cam_pipeline_layout, &cam_shader, "fs_piece", over);
        let shape_pipeline = pipeline("shapes", &shape_pipeline_layout, &shape_shader, "fs", over);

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
            patterns,
            letters,
            others: lettering::Others::default(),
            sheets,
            vertex_buffer,
            cam: None,
        }
    }

    /// A texture to draw from, with its smaller sizes if `levels` has them.
    fn texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, format: wgpu::TextureFormat, (width, height): (usize, usize), levels: Vec<Vec<u8>>) -> wgpu::Texture {
        let size = |level: usize| wgpu::Extent3d { width: (width >> level) as u32, height: (height >> level) as u32, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: size(0),
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, pixels) in levels.iter().enumerate() {
            let size = size(level);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(pixels.len() as u32 / size.height), rows_per_image: Some(size.height) },
                size,
            );
        }
        texture
    }

    /// Makes games' sheets of pictures on a thread from now on, so that no
    /// frame waits for one. Until a sheet is ready its pictures are left out.
    pub fn make_sheets_behind(&mut self) {
        self.sheets.make_behind();
    }

    /// Follows this many rays each way for a texel of the sheets of pictures
    /// made from now on: more is smoother and slower.
    pub fn set_sheet_samples(&mut self, samples: u32) {
        self.sheets.set_samples(samples);
    }

    /// Leaves this many pieces of the next sheets of pictures undrawn.
    #[cfg(test)]
    pub fn lose_pieces(&mut self, pieces: usize) {
        self.sheets.lose_pieces(pieces);
    }

    /// Why a game's sheet of pictures could not be made, if one could not. Its
    /// pictures are left out, and the app carries on.
    pub fn wrong_sheet(&self) -> Option<&str> {
        self.sheets.wrong()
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

    fn encode(&mut self, view: &wgpu::TextureView, camera: Option<(CamRect, Option<f32>)>, shapes: &Shapes) -> wgpu::CommandEncoder {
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
        self.others.next_frame();
        all.place_others(|face, letter| {
            self.others.place(face, letter, |(x, y), pixels| {
                let side = pixels.len().isqrt() as u32;
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &self.letters, mip_level: 0, origin: wgpu::Origin3d { x: x as u32, y: y as u32, z: 0 }, aspect: wgpu::TextureAspect::All },
                    pixels,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side), rows_per_image: Some(side) },
                    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                );
            })
        });
        self.queue.write_buffer(&self.vertex_buffer, 0, all.bytes());
        let (sheets, turns) = all.sheets();
        self.sheets.ready(sheets);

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
            // to draw it from the camera's texture, and wherever the sheet of
            // pictures in use changes. With no camera picture the pieces are
            // left out, and whatever was drawn under them shows.
            let shapes = |pass: &mut wgpu::RenderPass, from: u32, to: u32| {
                pass.set_pipeline(&self.shape_pipeline);
                pass.set_bind_group(0, &self.patterns, &[]);
                let next = turns.partition_point(|turn| turn.0 as u32 <= from);
                let mut sheet = next.checked_sub(1).map(|turn| turns[turn].1);
                let mut at = from;
                for &(start, following) in turns[next..].iter().chain([&(to as usize, 0)]) {
                    let end = (start as u32).min(to);
                    if end > at {
                        pass.set_bind_group(1, sheet.map_or(self.sheets.blank(), |sheet| self.sheets.get(sheets[sheet])), &[]);
                        pass.draw(at..end, 0..1);
                    }
                    (at, sheet) = (end, Some(following));
                    if at >= to {
                        break;
                    }
                }
            };
            let mut at = CAM_VERTS;
            for &patch in all.patches() {
                let patch = patch as u32;
                if patch > at {
                    shapes(&mut pass, at, patch);
                }
                if camera.is_some() {
                    pass.set_pipeline(&self.patch_pipeline);
                    pass.set_bind_group(0, &self.cam.as_ref().unwrap().1, &[]);
                    pass.draw(patch..patch + 6, 0..1);
                }
                at = patch + 6;
            }
            if (all.len() as u32) > at {
                shapes(&mut pass, at, all.len() as u32);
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
        self.draw_offscreen_over(None, shapes)
    }

    /// The same, over a camera picture given to `upload_camera`, as `draw` does.
    pub fn draw_offscreen_over(&mut self, camera: Option<(CamRect, Option<f32>)>, shapes: &Shapes) -> Result<Vec<u8>, String> {
        let texture = self.offscreen.clone().ok_or("This renderer draws to a window.")?;
        let view = texture.create_view(&Default::default());
        let mut encoder = self.encode(&view, camera, shapes);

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


#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::rgb;

    /// A camera picture of three upright stripes, red, green and blue from
    /// the camera's left, so blue is on the left of the mirrored screen.
    fn stripes() -> CamFrame {
        let (width, height) = (96u32, 60u32);
        let data = (0..width * height).flat_map(|i| [[0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255]][(i % width / 32) as usize]).collect();
        CamFrame { width, height, stride: width * 4, data }
    }

    #[test]
    fn pieces_of_the_camera_picture_are_cut_out_in_among_the_shapes() {
        let (w, h) = (480u32, 300u32);
        let mut renderer = Renderer::offscreen(w, h).unwrap();
        renderer.upload_camera(&stripes());
        let rect = CamRect::fill(w as f32, h as f32, 96.0 / 60.0);
        let mut g = Shapes::new(w as f32, h as f32);
        g.rect(0.0, 0.0, w as f32, h as f32, rgb(0x808080, 1.0));
        // A face from the red side of the screen, drawn at the left, and
        // under a black bar.
        g.camera_disc((400.0, 150.0, 40.0), 60.0, 60.0, 40.0);
        g.rect(50.0, 50.0, 20.0, 20.0, rgb(0x000000, 1.0));
        // The whole picture, small.
        g.camera_box(300.0, 200.0, 160.0, 90.0, 12.0);
        let pixels = renderer.draw_offscreen_over(Some((rect, None)), &g).unwrap();
        let at = |x: usize, y: usize| &pixels[(y * w as usize + x) * 4..][..3];
        let gray = at(200, 150).to_vec();
        assert_eq!(at(60, 32), [255, 0, 0], "the face");
        assert_eq!(at(60, 60), [0, 0, 0], "what is drawn over the face");
        assert_eq!(at(95, 95), gray, "outside the round face");
        assert_eq!([at(320, 245), at(380, 245), at(440, 245)], [[0, 0, 255], [0, 255, 0], [255, 0, 0]], "the small picture");
        assert_eq!(at(301, 201), gray, "its round corner");
    }
}
