use std::{collections::HashMap, mem::size_of, sync::Arc, time::Instant};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    resolution: [f32; 2],
    time: f32,
    scene: f32,
    intensity: f32,
    speed: f32,
    vignette: f32,
    grain: f32,
    rain: f32,
    particles: f32,
    glow: f32,
    padding: f32,
}

pub struct WallpaperSurface {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    scene: String,
    started: Instant,
    effects: HashMap<String, f32>,
}

pub struct GpuRenderer {
    _instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
}

impl GpuRenderer {
    pub fn new(first_window: Arc<Window>, scene: String) -> Result<(Self, WallpaperSurface), String> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(first_window.clone()).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        })).ok_or_else(|| "No compatible GPU adapter was found".to_owned())?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Aura wallpaper renderer"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        )).map_err(|e| format!("GPU device request failed: {e}"))?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities.formats.iter().copied().find(|format| format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "The display surface has no supported pixel format".to_owned())?;

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Aura scene uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<Globals>() as u64),
                },
                count: None,
            }],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Aura native wallpaper scenes"),
            source: wgpu::ShaderSource::Wgsl(include_str!("wallpaper.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Aura scene pipeline layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let targets = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::REPLACE),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Aura full-screen shader"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            multiview: None,
            cache: None,
        });

        let renderer = Self {
            _instance: instance,
            adapter,
            device,
            queue,
            pipeline,
            bind_group_layout,
            format,
        };
        let first = renderer.add_surface(first_window, surface, scene)?;
        Ok((renderer, first))
    }

    pub fn add_window(&self, window: Arc<Window>, scene: String) -> Result<WallpaperSurface, String> {
        let surface = self._instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        self.add_surface(window, surface, scene)
    }

    fn add_surface(&self, window: Arc<Window>, surface: wgpu::Surface<'static>, scene: String) -> Result<WallpaperSurface, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        let capabilities = surface.get_capabilities(&self.adapter);
        if !capabilities.formats.contains(&self.format) {
            return Err("The monitor surface does not support the renderer's pixel format".to_owned());
        }
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.format,
            width,
            height,
            present_mode: capabilities.present_modes.iter().copied().find(|mode| *mode == wgpu::PresentMode::Fifo)
                .unwrap_or(wgpu::PresentMode::AutoVsync),
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&self.device, &config);

        let initial = Globals {
            resolution: [width as f32, height as f32],
            time: 0.0,
            scene: scene_index(&scene),
            intensity: 1.0,
            speed: 1.0,
            vignette: 0.35,
            grain: 0.08,
            rain: 0.0,
            particles: 0.0,
            glow: 0.45,
            padding: 0.0,
        };
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Aura scene parameters"),
            contents: bytemuck::bytes_of(&initial),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Aura scene parameters binding"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });

        Ok(WallpaperSurface {
            window,
            surface,
            config,
            uniform,
            bind_group,
            scene,
            started: Instant::now(),
            effects: HashMap::new(),
        })
    }

    pub fn render(&self, target: &mut WallpaperSurface, paused: bool) {
        if paused { return; }
        let size: PhysicalSize<u32> = target.window.inner_size();
        if size.width == 0 || size.height == 0 { return; }
        if target.config.width != size.width || target.config.height != size.height {
            target.config.width = size.width;
            target.config.height = size.height;
            target.surface.configure(&self.device, &target.config);
        }

        let value = |key: &str, fallback: f32| target.effects.get(key).copied().unwrap_or(fallback);
        let globals = Globals {
            resolution: [size.width as f32, size.height as f32],
            time: target.started.elapsed().as_secs_f32(),
            scene: scene_index(&target.scene),
            intensity: value("intensity", 1.0),
            speed: value("speed", 1.0),
            vignette: value("vignette", 0.35),
            grain: value("grain", 0.08),
            rain: value("rain", if target.scene == "rainline" { 0.4 } else { 0.0 }),
            particles: value("particles", if target.scene == "aurora" { 0.28 } else { 0.0 }),
            glow: value("glow", 0.45),
            padding: 0.0,
        };
        self.queue.write_buffer(&target.uniform, 0, bytemuck::bytes_of(&globals));

        let frame = match target.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                target.surface.configure(&self.device, &target.config);
                return;
            }
            Err(wgpu::SurfaceError::Timeout) => return,
            Err(wgpu::SurfaceError::OutOfMemory) => {
                eprintln!("Aura: GPU ran out of memory; stopping wallpaper updates.");
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Aura wallpaper frame"),
        });
        {
            let color_attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Aura wallpaper pass"),
                color_attachments: &color_attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &target.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
    }

    pub fn set_effects(&self, target: &mut WallpaperSurface, settings: &serde_json::Value) {
        target.effects.clear();
        for key in ["intensity", "speed", "vignette", "grain", "rain", "particles", "glow"] {
            if let Some(value) = settings.get(key).and_then(serde_json::Value::as_f64) {
                target.effects.insert(key.to_owned(), (value as f32).clamp(0.0, if key == "speed" { 3.0 } else if key == "intensity" { 1.5 } else { 1.0 }));
            }
        }
    }
}

fn scene_index(scene: &str) -> f32 {
    match scene {
        "aurora" => 0.0,
        "event-horizon" => 1.0,
        "silk-cascade" => 2.0,
        "rainline" => 3.0,
        _ => 0.0,
    }
}
