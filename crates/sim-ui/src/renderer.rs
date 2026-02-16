use bytemuck::Zeroable;
use sim_core::{Circuit, WireId};

use sim_editor::camera::Camera;
use sim_editor::grid::{self, GridUniforms};
use crate::text::TextOverlay;
use crate::wire_renderer::WireRenderer;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

pub struct RenderState {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    grid_pipeline: wgpu::RenderPipeline,
    grid_uniform_buffer: wgpu::Buffer,
    grid_bind_group: wgpu::BindGroup,
    wire_renderer: WireRenderer,
    text_overlay: TextOverlay,
}

impl RenderState {
    /// Initializes the wgpu device, surface, and queue for the given window.
    pub async fn new(window: Arc<Window>) -> Self {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("failed to find a suitable GPU adapter");

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("failed to request GPU device");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        // Uniform buffer for grid shader parameters
        let grid_uniform_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("grid uniforms"),
                contents: bytemuck::bytes_of(&GridUniforms::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("grid bind group layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let grid_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: grid_uniform_buffer.as_entire_binding(),
            }],
        });

        let grid_pipeline = create_grid_pipeline(&device, format, &bind_group_layout);
        let wire_renderer = WireRenderer::new(&device, format);
        let text_overlay = TextOverlay::new(&device, &queue, format);

        Self {
            device,
            queue,
            surface,
            surface_config,
            grid_pipeline,
            grid_uniform_buffer,
            grid_bind_group,
            wire_renderer,
            text_overlay,
        }
    }

    /// Reconfigures the surface for a new window size.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_config.width = width.max(1);
        self.surface_config.height = height.max(1);
        self.surface.configure(&self.device, &self.surface_config);
    }

    /// Renders a single frame: clears to dark background, draws the dot grid,
    /// then wires, then text labels on top.
    pub fn render(
        &mut self,
        camera: &Camera,
        circuit: &Circuit,
        preview_wire: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
        selected_wire: Option<(WireId, (f64, f64))>,
        hover_indicator: Option<(f64, f64)>,
        snap_indicator: Option<(f64, f64)>,
        sim_active: bool,
        sim_running: bool,
    ) {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost) => return,
            Err(wgpu::SurfaceError::OutOfMemory) => panic!("GPU out of memory"),
            Err(e) => {
                log::warn!("surface error: {e}");
                return;
            }
        };

        // Update uniform buffer with current camera state
        let uniforms = grid::build_uniforms(camera);
        self.queue
            .write_buffer(&self.grid_uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Update wire vertices
        self.wire_renderer.update(
            &self.device,
            &self.queue,
            camera,
            circuit,
            preview_wire,
            selected_wire,
            hover_indicator,
            snap_indicator,
            sim_active,
        );

        // Prepare text glyphs for this frame
        self.text_overlay
            .update(&self.device, &self.queue, camera, sim_running);

        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // #1a1a2e converted from sRGB to linear
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.00899,
                            g: 0.00899,
                            b: 0.02732,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            // 1. Grid background
            render_pass.set_pipeline(&self.grid_pipeline);
            render_pass.set_bind_group(0, &self.grid_bind_group, &[]);
            render_pass.draw(0..3, 0..1);

            // 2. Wire line segments (committed + preview)
            self.wire_renderer.render(&mut render_pass);

            // 3. Text labels on top
            self.text_overlay.render(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        self.text_overlay.trim();
    }
}

/// Creates the render pipeline for drawing the procedural grid.
fn create_grid_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("grid shader"),
        source: wgpu::ShaderSource::Wgsl(sim_editor::GRID_SHADER_WGSL.into()),
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("grid pipeline layout"),
        bind_group_layouts: &[bind_group_layout],
        immediate_size: 0,
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("grid pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[], // No vertex buffer — positions from vertex_index
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
