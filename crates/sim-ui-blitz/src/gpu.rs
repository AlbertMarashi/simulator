//! GPU rendering backend — wgpu surface on the parent OS window.
//!
//! The Dioxus webview is a transparent child window overlaid on top.
//! This module renders the circuit grid + wires underneath.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use bytemuck::Zeroable;
use dioxus::desktop::tao::window::Window;
use wgpu::util::DeviceExt;

use sim_core::{Circuit, NodeId, WireId};
use sim_editor::camera::Camera;
use sim_editor::grid::{self, GridUniforms};
use sim_editor::wire_geometry::{self, VERTEX_SIZE};

/// Dark background color (#0a0a16 in sRGB → linear).
const BACKGROUND_COLOR: wgpu::Color = wgpu::Color {
    r: 0.00899,
    g: 0.00899,
    b: 0.02732,
    a: 1.0,
};

/// Thread-safe wrapper around the GPU resources.
/// Uses interior mutability so we can hold it in an `Arc`.
pub struct Gpu {
    inner: Mutex<GpuInner>,
    /// Canvas viewport rect in physical pixels, updated from the webview.
    pub canvas_x: AtomicU32,
    pub canvas_y: AtomicU32,
    pub canvas_w: AtomicU32,
    pub canvas_h: AtomicU32,
}

struct GpuInner {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    grid_pipeline: wgpu::RenderPipeline,
    grid_uniform_buffer: wgpu::Buffer,
    grid_bind_group: wgpu::BindGroup,
    wire_pipeline: wgpu::RenderPipeline,
    wire_vertex_buffer: wgpu::Buffer,
    wire_vertex_count: u32,
    wire_buffer_capacity: u64,
}

impl Gpu {
    /// Create the GPU context for a window. Must be called from the main thread
    /// before the webview is created.
    ///
    /// SAFETY: We transmute the surface lifetime to 'static because the window
    /// (held in an Arc by dioxus-desktop) outlives the surface in practice.
    /// The Gpu struct is dropped before the window.
    pub fn new(window: Arc<Window>) -> Self {
        let inner = pollster::block_on(Self::init(window));
        Self {
            inner: Mutex::new(inner),
            canvas_x: AtomicU32::new(0),
            canvas_y: AtomicU32::new(0),
            canvas_w: AtomicU32::new(0),
            canvas_h: AtomicU32::new(0),
        }
    }

    /// Update the canvas viewport rect (in physical pixels).
    pub fn set_canvas_rect(&self, x: u32, y: u32, w: u32, h: u32) {
        self.canvas_x.store(x, Ordering::Relaxed);
        self.canvas_y.store(y, Ordering::Relaxed);
        self.canvas_w.store(w, Ordering::Relaxed);
        self.canvas_h.store(h, Ordering::Relaxed);
    }

    fn canvas_rect(&self) -> (u32, u32, u32, u32) {
        (
            self.canvas_x.load(Ordering::Relaxed),
            self.canvas_y.load(Ordering::Relaxed),
            self.canvas_w.load(Ordering::Relaxed),
            self.canvas_h.load(Ordering::Relaxed),
        )
    }

    async fn init(window: Arc<Window>) -> GpuInner {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());

        // SAFETY: The Arc<Window> is owned by dioxus-desktop and outlives our surface.
        let surface: wgpu::Surface<'static> = unsafe {
            std::mem::transmute::<wgpu::Surface<'_>, wgpu::Surface<'static>>(
                instance.create_surface(window.clone()).unwrap(),
            )
        };

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("failed to find GPU adapter");

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("failed to request GPU device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats[0];

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::PostMultiplied,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        // ── Grid pipeline ──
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

        let grid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grid shader"),
            source: wgpu::ShaderSource::Wgsl(sim_editor::GRID_SHADER_WGSL.into()),
        });

        let grid_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("grid pipeline layout"),
                bind_group_layouts: &[&bind_group_layout],
                immediate_size: 0,
            });

        let grid_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("grid pipeline"),
                layout: Some(&grid_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &grid_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &grid_shader,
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
            });

        // ── Wire pipeline ──
        let wire_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wire shader"),
            source: wgpu::ShaderSource::Wgsl(sim_editor::WIRE_SHADER_WGSL.into()),
        });

        let wire_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("wire pipeline layout"),
                bind_group_layouts: &[],
                immediate_size: 0,
            });

        let wire_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("wire pipeline"),
                layout: Some(&wire_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &wire_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: VERTEX_SIZE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 0,
                                shader_location: 0,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x4,
                                offset: 8,
                                shader_location: 1,
                            },
                        ],
                    }],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &wire_shader,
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
            });

        let initial_capacity = 256u64;
        let wire_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wire vertex buffer"),
            size: initial_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        GpuInner {
            device,
            queue,
            surface,
            surface_config,
            grid_pipeline,
            grid_uniform_buffer,
            grid_bind_group,
            wire_pipeline,
            wire_vertex_buffer,
            wire_vertex_count: 0,
            wire_buffer_capacity: initial_capacity,
        }
    }

    pub fn resize(&self, width: u32, height: u32) {
        if let Ok(mut g) = self.inner.lock() {
            g.surface_config.width = width.max(1);
            g.surface_config.height = height.max(1);
            g.surface.configure(&g.device, &g.surface_config);
        }
    }

    pub fn render(
        &self,
        camera: &Camera,
        circuit: &Circuit,
        preview_wire: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
        selected_wire: Option<(WireId, (f64, f64))>,
        hover_indicator: Option<(f64, f64)>,
        snap_indicator: Option<(f64, f64)>,
        sim_active: bool,
        transistor_channel_preview: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
        transistor_pending_channel: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
        transistor_gate_preview: Option<((f64, f64), (f64, f64))>,
        toggle_nodes: &HashSet<NodeId>,
    ) {
        let (cx, cy, cw, ch) = self.canvas_rect();
        if cw == 0 || ch == 0 {
            // Canvas rect not yet known — just clear to transparent
            self.render_clear();
            return;
        }

        let Ok(mut g) = self.inner.lock() else { return };

        let frame = match g.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost) => return,
            Err(wgpu::SurfaceError::OutOfMemory) => panic!("GPU out of memory"),
            Err(e) => {
                log::warn!("surface error: {e}");
                return;
            }
        };

        // Update grid uniforms
        let uniforms = grid::build_uniforms(camera);
        g.queue
            .write_buffer(&g.grid_uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Update wire vertices
        let vertices = wire_geometry::build_vertices(
            camera,
            circuit,
            preview_wire,
            selected_wire,
            hover_indicator,
            snap_indicator,
            sim_active,
            transistor_channel_preview,
            transistor_pending_channel,
            transistor_gate_preview,
            toggle_nodes,
        );
        g.wire_vertex_count = vertices.len() as u32;
        if g.wire_vertex_count > 0 {
            let data = bytemuck::cast_slice(&vertices);
            let needed = data.len() as u64;
            if needed > g.wire_buffer_capacity {
                g.wire_buffer_capacity = needed.max(g.wire_buffer_capacity * 2);
                g.wire_vertex_buffer = g.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("wire vertex buffer"),
                    size: g.wire_buffer_capacity,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            g.queue.write_buffer(&g.wire_vertex_buffer, 0, data);
        }

        let view = frame.texture.create_view(&Default::default());
        let mut encoder = g
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        // Clamp canvas rect to surface bounds
        let sw = g.surface_config.width;
        let sh = g.surface_config.height;
        let vx = cx.min(sw);
        let vy = cy.min(sh);
        let vw = cw.min(sw.saturating_sub(vx));
        let vh = ch.min(sh.saturating_sub(vy));

        {
            // First pass: clear entire surface to transparent
            let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(BACKGROUND_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
        }

        if vw > 0 && vh > 0 {
            // Second pass: render grid + wires within the canvas viewport
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("canvas pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            rpass.set_viewport(vx as f32, vy as f32, vw as f32, vh as f32, 0.0, 1.0);
            rpass.set_scissor_rect(vx, vy, vw, vh);

            // Grid
            rpass.set_pipeline(&g.grid_pipeline);
            rpass.set_bind_group(0, &g.grid_bind_group, &[]);
            rpass.draw(0..3, 0..1);

            // Wires
            if g.wire_vertex_count > 0 {
                rpass.set_pipeline(&g.wire_pipeline);
                rpass.set_vertex_buffer(0, g.wire_vertex_buffer.slice(..));
                rpass.draw(0..g.wire_vertex_count, 0..1);
            }
        }

        g.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }

    /// Render a single clear frame (transparent).
    pub fn render_clear(&self) {
        let Ok(g) = self.inner.lock() else { return };
        let frame = match g.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(_) => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = g
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(BACKGROUND_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
        }
        g.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}
