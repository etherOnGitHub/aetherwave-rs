use crate::context::GpuContext;
use crate::uniforms::SceneUniforms;
use crate::uniforms::spectral_waves;
use aetherwave_waves::{ACTIVE_PROFILE, PARTIAL_COUNT};

use wgpu::util::DeviceExt;

const SHADER: &str = include_str!("../../../shaders/spectrum.wgsl");

const AUDIO_BLEND_SECONDS: f32 = 1.5;

pub struct Renderer {
    context: GpuContext,
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    uniforms: SceneUniforms,
    audio_waves: [[f32; 4]; PARTIAL_COUNT],
    audio_blend: f32,
}

impl Renderer {
    pub fn new(context: GpuContext) -> Self {
        let uniforms = SceneUniforms::new(context.config.width, context.config.height);

        let uniform_buffer = context
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Scene Uniform Buffer"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let shader = context
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Spectral Field Shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });

        let pipeline = context
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Spectral Field Pipeline"),
                layout: None,

                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },

                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),

                    targets: &[Some(wgpu::ColorTargetState {
                        format: context.config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });
        let bind_group_layout = pipeline.get_bind_group_layout(0);

        let bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Scene Bind Group"),
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                }],
            });

        Self {
            context,
            pipeline,
            uniform_buffer,
            bind_group,
            uniforms,
            audio_waves: spectral_waves(&ACTIVE_PROFILE),
            audio_blend: 0.0,
        }
    }

    pub fn render(&self) -> Result<(), wgpu::SurfaceError> {
        // Retry once after a stale or lost swap chain. Propagate fatal errors.
        let ctx = &self.context;
        let frame = match ctx.surface.get_current_texture() {
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                ctx.surface.configure(&ctx.device, &ctx.config);
                ctx.surface.get_current_texture()?
            }
            result => result?,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder =
            self.context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("aetherwave Frame Encoder"),
                });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spectal Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.context.queue.submit(std::iter::once(encoder.finish()));
        frame.present();

        Ok(())
    }

    pub fn update(&mut self, elapsed_seconds: f32, audio_enabled: bool) {
        if self.context.resize() {
            self.uniforms.aspect_ratio = self.context.aspect_ratio();
        }

        let delta = (elapsed_seconds - self.uniforms.time).clamp(0.0, 0.1);

        self.uniforms.time = elapsed_seconds;

        let target = if audio_enabled { 1.0 } else { 0.0 };

        let smoothing = 1.0 - (-delta / AUDIO_BLEND_SECONDS).exp();

        self.audio_blend += (target - self.audio_blend) * smoothing;

        self.uniforms
            .blend_waves(&self.audio_waves, self.audio_blend);

        self.context.queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&self.uniforms),
        );
    }
}
