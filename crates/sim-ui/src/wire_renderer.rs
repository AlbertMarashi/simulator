//! GPU renderer for wires — pipeline and buffer management only.
//! Geometry generation is handled by `sim_editor::wire_geometry`.

use sim_editor::camera::Camera;
use sim_editor::wire_geometry::{self, VERTEX_SIZE};
use sim_core::{Circuit, WireId};

/// Renders wires as filled quads using `PrimitiveTopology::TriangleList`.
pub struct WireRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
    buffer_capacity: u64,
}

impl WireRenderer {
    /// Creates the wire pipeline and an initial empty vertex buffer.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wire shader"),
            source: wgpu::ShaderSource::Wgsl(sim_editor::WIRE_SHADER_WGSL.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wire pipeline layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wire pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: VERTEX_SIZE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        // position: float32x2 at offset 0
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        // color: float32x4 at offset 8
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
        });

        // Start with a small buffer; it grows as needed.
        let initial_capacity = 256u64;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wire vertex buffer"),
            size: initial_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            vertex_buffer,
            vertex_count: 0,
            buffer_capacity: initial_capacity,
        }
    }

    /// Rebuilds the vertex buffer from circuit state.
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        circuit: &Circuit,
        preview_wire: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
        selected_wire: Option<(WireId, (f64, f64))>,
        hover_indicator: Option<(f64, f64)>,
        snap_indicator: Option<(f64, f64)>,
        sim_active: bool,
    ) {
        let vertices = wire_geometry::build_vertices(
            camera,
            circuit,
            preview_wire,
            selected_wire,
            hover_indicator,
            snap_indicator,
            sim_active,
            None, // transistor_channel_preview
            None, // transistor_pending_channel
            None, // transistor_gate_preview
            &std::collections::HashSet::new(), // toggle_nodes
        );

        self.vertex_count = vertices.len() as u32;

        if self.vertex_count == 0 {
            return;
        }

        let data = bytemuck::cast_slice(&vertices);
        let needed = data.len() as u64;

        if needed > self.buffer_capacity {
            self.buffer_capacity = needed.max(self.buffer_capacity * 2);
            self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wire vertex buffer"),
                size: self.buffer_capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertex_buffer, 0, data);
    }

    /// Draws the wire quads into the given render pass.
    pub fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if self.vertex_count == 0 {
            return;
        }
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.draw(0..self.vertex_count, 0..1);
    }
}
