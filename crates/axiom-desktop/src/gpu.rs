//! One device generation. Queue writes are ordered after the previous submission.
use crate::{
    layout::{Frame, Layout, MAX_SIDE},
    scene::{self, Canvas, INK, Paint},
};
use cosmic_text::{CacheKey, FontSystem, PhysicalGlyph, SwashCache, SwashContent};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use wgpu::*;
use winit::window::Window;

const SIDE: u32 = 2048;
const STRIDE: usize = 36;
const QUADS: usize = 65536;
pub const MANAGED: usize = SIDE as usize * SIDE as usize * 4 + STRIDE * QUADS;
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Fault {
    Adapter,
    Surface,
    Device,
    Shader,
    Timeout,
    Resize,
    Budget,
    Layout,
}
#[derive(Default, Clone, Copy)]
pub struct Metrics {
    pub hits: u32,
    pub misses: u32,
    pub instances: usize,
    pub prepare_us: u128,
    pub acquire_us: u128,
}
#[derive(Default, Clone, Copy)]
struct Tile {
    uv: [u32; 4],
    dx: i32,
    dy: i32,
    color: bool,
}
#[derive(Default)]
struct Shelves {
    x: u32,
    y: u32,
    h: u32,
}
impl Shelves {
    fn claim(&mut self, w: u32, h: u32) -> Result<[u32; 4], Fault> {
        if w > 512 || h > 512 {
            return Err(Fault::Budget);
        }
        if self.x + w > SIDE {
            self.x = 0;
            self.y += self.h;
            self.h = 0
        }
        if self.y + h > SIDE {
            return Err(Fault::Budget);
        }
        let rect = [self.x, self.y, w, h];
        self.x += w;
        self.h = self.h.max(h);
        Ok(rect)
    }
}
struct Atlas {
    tiles: HashMap<CacheKey, Tile>,
    shelves: Shelves,
    swash: SwashCache,
    scratch: Vec<u8>,
}
impl Atlas {
    fn reset(&mut self) {
        self.tiles.clear();
        self.shelves = Shelves::default()
    }
    fn insert(
        &mut self,
        fonts: &mut FontSystem,
        key: CacheKey,
        q: &Queue,
        t: &Texture,
    ) -> Result<Tile, Fault> {
        if self.tiles.len() >= 16384 {
            return Err(Fault::Budget);
        }
        let Some(image) = self.swash.get_image_uncached(fonts, key) else {
            self.tiles.insert(key, Tile::default());
            return Ok(Tile::default());
        };
        let p = image.placement;
        let [x, y, w, h] = self.shelves.claim(p.width, p.height)?;
        let color = image.content == SwashContent::Color;
        if w * h > 0 {
            let data = match image.content {
                SwashContent::Color => &image.data,
                SwashContent::Mask => {
                    self.scratch.clear();
                    self.scratch
                        .extend(image.data.iter().flat_map(|a| [255, 255, 255, *a]));
                    &self.scratch
                }
                SwashContent::SubpixelMask => return Err(Fault::Layout),
            };
            if data.len() != 4 * (w * h) as usize {
                return Err(Fault::Layout);
            }
            q.write_texture(
                TexelCopyTextureInfo {
                    texture: t,
                    mip_level: 0,
                    origin: Origin3d { x, y, z: 0 },
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let tile = Tile {
            uv: [x, y, w, h],
            dx: p.left,
            dy: p.top,
            color,
        };
        self.tiles.insert(key, tile);
        Ok(tile)
    }
}
struct Batch<'a> {
    fonts: &'a mut FontSystem,
    atlas: &'a mut Atlas,
    q: &'a Queue,
    t: &'a Texture,
    bytes: &'a mut Vec<u8>,
    size: [f32; 2],
    error: Option<Fault>,
    metrics: Metrics,
}
impl Batch<'_> {
    fn push(&mut self, [x, y, w, h]: [f32; 4], uv: [f32; 4], rgba: scene::Color) {
        let [width, height] = self.size;
        if self.error.is_some()
            || w <= 0.
            || h <= 0.
            || x >= width
            || y >= height
            || x + w <= 0.
            || y + h <= 0.
        {
            return;
        }
        if self.bytes.len() >= STRIDE * QUADS {
            self.error = Some(Fault::Budget);
            return;
        }
        let clip = [
            x * 2. / width - 1.,
            1. - y * 2. / height,
            w * 2. / width,
            -h * 2. / height,
        ];
        if clip.iter().any(|v| !v.is_finite()) {
            self.error = Some(Fault::Layout);
            return;
        }
        for v in clip.into_iter().chain(uv) {
            self.bytes.extend_from_slice(&v.to_le_bytes())
        }
        self.bytes.extend_from_slice(&rgba);
        self.metrics.instances += 1;
    }
}
impl Canvas for Batch<'_> {
    fn rect(&mut self, bounds: [f32; 4], rgba: scene::Color) {
        self.push(bounds, [-1., 0., 0., 0.], rgba)
    }
    fn glyph(&mut self, g: PhysicalGlyph) {
        if self.error.is_some() {
            return;
        }
        let key = g.cache_key;
        let tile = if let Some(tile) = self.atlas.tiles.get(&key) {
            self.metrics.hits += 1;
            *tile
        } else {
            self.metrics.misses += 1;
            match self.atlas.insert(self.fonts, key, self.q, self.t) {
                Ok(tile) => tile,
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        };
        let uv = tile.uv.map(|n| n as f32);
        self.push(
            [
                g.x as f32 + tile.dx as f32,
                g.y as f32 - tile.dy as f32,
                uv[2],
                uv[3],
            ],
            uv,
            if tile.color { [255; 4] } else { INK },
        );
    }
}
pub struct Gpu {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    device: Device,
    q: Queue,
    pipeline: RenderPipeline,
    texture: Texture,
    group: BindGroup,
    instances: Buffer,
    atlas: Atlas,
    bytes: Vec<u8>,
    lost: Arc<AtomicBool>,
    configured: bool,
}
#[derive(Clone, Copy)]
pub struct Options {
    pub backends: Backends,
    pub power: PowerPreference,
    pub software: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            backends: Backends::PRIMARY,
            power: PowerPreference::LowPower,
            software: false,
        }
    }
}
impl Gpu {
    /// Synthetic probe only. Exercise the same notification consumed by draw.
    pub fn simulate_loss(&self) {
        self.lost.store(true, Ordering::Release);
    }

    pub fn open(window: Arc<Window>, options: Options) -> Result<Self, Fault> {
        if !Instance::enabled_backend_features().intersects(options.backends) {
            return Err(Fault::Adapter);
        }
        let instance = Instance::new(&InstanceDescriptor {
            backends: options.backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window)
            .map_err(|_| Fault::Surface)?;
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: options.power,
            force_fallback_adapter: options.software,
            compatible_surface: Some(&surface),
        }))
        .map_err(|_| Fault::Adapter)?;
        let info = adapter.get_info();
        eprintln!(
            "adapter={} backend={:?} type={:?} managed_bytes={MANAGED}",
            info.name, info.backend, info.device_type
        );
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or(Fault::Surface)?;
        config.format = caps
            .formats
            .into_iter()
            .find(TextureFormat::is_srgb)
            .ok_or(Fault::Surface)?;
        config.present_mode = PresentMode::Fifo;
        config.desired_maximum_frame_latency = 2;
        let (device, q) = pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
            .map_err(|_| Fault::Device)?;
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Release));
        let flag = lost.clone();
        device.on_uncaptured_error(Box::new(move |_: wgpu::Error| {
            flag.store(true, Ordering::Release)
        }));
        device.push_error_scope(ErrorFilter::Validation);
        let shader = device.create_shader_module(include_wgsl!("quads.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("quad"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: STRIDE as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Unorm8x4],
                }],
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("shade"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        if pollster::block_on(device.pop_error_scope()).is_some() {
            return Err(Fault::Shader);
        }
        let texture = device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&texture.create_view(&Default::default())),
            }],
        });
        let instances = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (QUADS * STRIDE) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        if lost.load(Ordering::Acquire) {
            return Err(Fault::Device);
        }
        Ok(Self {
            surface,
            config,
            device,
            q,
            pipeline,
            texture,
            group,
            instances,
            atlas: Atlas {
                swash: SwashCache::new(),
                tiles: HashMap::new(),
                shelves: Shelves::default(),
                scratch: Vec::new(),
            },
            bytes: Vec::new(),
            lost,
            configured: false,
        })
    }
    pub fn draw(
        &mut self,
        window: &Window,
        layout: &mut Layout,
        frame: &Frame,
        paint: &Paint<'_>,
    ) -> Result<Metrics, Fault> {
        let start = Instant::now();
        let v = &frame.viewport;
        if self.lost.load(Ordering::Acquire) {
            return Err(Fault::Device);
        }
        if !valid_size(v.width, v.height) {
            return Err(Fault::Budget);
        }
        if !self.configured || self.config.width != v.width || self.config.height != v.height {
            self.config.width = v.width;
            self.config.height = v.height;
            self.surface.configure(&self.device, &self.config);
            self.configured = true;
        }
        let mut retried = false;
        let mut metrics = loop {
            self.bytes.clear();
            let mut batch = Batch {
                fonts: &mut layout.fonts,
                atlas: &mut self.atlas,
                q: &self.q,
                t: &self.texture,
                bytes: &mut self.bytes,
                size: [v.width as f32, v.height as f32],
                error: None,
                metrics: Metrics::default(),
            };
            frame.paint(paint, &mut batch).map_err(|_| Fault::Layout)?;
            match batch.error {
                None => break batch.metrics,
                Some(Fault::Budget) if !retried => {
                    retried = true;
                    self.atlas.reset();
                    self.q.submit([]);
                }
                Some(error) => {
                    self.q.submit([]);
                    return Err(error);
                }
            }
        };
        metrics.prepare_us = start.elapsed().as_micros();
        let acquire = Instant::now();
        let output = self.surface.get_current_texture().map_err(|e| {
            self.configured = false;
            surface_error(e)
        })?;
        metrics.acquire_us = acquire.elapsed().as_micros();
        self.configured = !output.suboptimal;
        let target = output.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(wgpu::Color {
                            r: 0.009,
                            g: 0.013,
                            b: 0.02,
                            a: 1.,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if !self.bytes.is_empty() {
                self.q.write_buffer(&self.instances, 0, &self.bytes);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.set_scissor_rect(0, 0, v.width, v.height);
                pass.draw(0..4, 0..metrics.instances as u32);
            }
        }
        self.q.submit([encoder.finish()]);
        window.pre_present_notify();
        output.present();
        if self.lost.load(Ordering::Acquire) {
            return Err(Fault::Device);
        }
        Ok(metrics)
    }
}
pub fn valid_size(w: u32, h: u32) -> bool {
    (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h)
}
fn surface_error(e: SurfaceError) -> Fault {
    match e {
        SurfaceError::Timeout => Fault::Timeout,
        SurfaceError::Outdated => Fault::Resize,
        SurfaceError::Lost => Fault::Surface,
        SurfaceError::OutOfMemory | SurfaceError::Other => Fault::Device,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_budget_shelf_exhaustion_and_eviction() {
        let mut a = Shelves::default();
        for i in 0..16 {
            assert_eq!(
                a.claim(512, 512),
                Ok([(i % 4) * 512, (i / 4) * 512, 512, 512])
            );
        }
        assert_eq!(a.claim(1, 1), Err(Fault::Budget));
        a = Shelves::default();
        assert_eq!(a.claim(513, 1), Err(Fault::Budget));
        assert_eq!(a.claim(2, 1), Ok([0, 0, 2, 1]));
        assert_eq!(MANAGED, 19_136_512);
    }
    #[test]
    fn surface_policy() {
        assert!(!valid_size(0, 500));
        assert!(!valid_size(500, 0));
        assert!(!valid_size(u32::MAX, 1));
        assert_eq!(surface_error(SurfaceError::Outdated), Fault::Resize);
        assert_eq!(surface_error(SurfaceError::Lost), Fault::Surface);
        assert_eq!(surface_error(SurfaceError::Timeout), Fault::Timeout);
        assert_eq!(surface_error(SurfaceError::OutOfMemory), Fault::Device);
    }
}
