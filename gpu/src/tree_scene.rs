//! The contribution tree's GPU surface: the world (`world.rs`) seen through the camera
//! (`view.rs`). It opens on the intro (`intro.rs`); once the tree stands, a tap flips `flat` and
//! the surface eases the camera from the 3D view to the flat one, where every cell lands on its
//! box of the grid at its own colour, and back.

use exact_gpu::{wgpu, Frame, Surface, SurfaceError, Value};

use crate::intro::Stage;
use crate::scene::Scene;
use crate::view::{ease_in_out_cubic, Camera};
use crate::world::{Instance, Look, World};

/// How fast the view chases the flat target, per second.
const LERP_SPEED: f32 = 4.0;
/// The box grid's half gap and corner radius, in CSS pixels.
const GAP: f32 = 0.5;
const RADIUS: f32 = 2.0;
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const STRIDE: u64 = 32;
const UNIFORMS: u64 = 112;

pub struct TreeScene {
    text: String,
    sky: [f32; 3],
    world: Option<World>,
    flat: bool,
    raw: f32,
    reduce: bool,
    last_ms: Option<f64>,
    /// When the intro began, on the frame clock.
    intro_from: Option<f64>,
    record: String,
    published: Option<String>,
    gpu: Option<Gpu>,
}

struct Gpu {
    format: wgpu::TextureFormat,
    sky: wgpu::RenderPipeline,
    blocks: wgpu::RenderPipeline,
    balls: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
    targets: Option<Targets>,
}

struct Targets {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

impl TreeScene {
    pub fn new() -> Self {
        TreeScene {
            text: String::new(),
            sky: [0.0; 3],
            world: None,
            flat: false,
            raw: 0.0,
            reduce: false,
            last_ms: None,
            intro_from: None,
            record: String::new(),
            published: None,
            gpu: None,
        }
    }

    fn set_scene(&mut self, text: String) -> Result<(), SurfaceError> {
        let scene = Scene::parse(&text).map_err(SurfaceError)?;
        self.sky = scene.sky.map(|v| v as f32 / 255.0);
        self.world = Some(World::new(&scene));
        self.intro_from = None;
        self.text = text;
        Ok(())
    }

    /// Seconds into the intro; it is over already for someone who'd rather not watch it.
    fn seconds(&mut self, now: f64) -> f32 {
        let from = *self.intro_from.get_or_insert(now);
        if self.reduce {
            f32::INFINITY
        } else {
            ((now - from) / 1000.0) as f32
        }
    }

    /// The record the app reads as `exactSurface("tree_scene")`, kept for when it changes.
    fn publish(&mut self, world: &World, stage: Stage, snow: &str) {
        let count = |look| world.pieces.iter().filter(|p| p.look == look).count();
        let record = format!(
            "{{\"stage\":\"{}\",\"blocks\":{},\"ornaments\":{},\"days\":{},\"flakes\":{},\"snow\":\"{snow}\"}}",
            stage.name(),
            count(Look::Block),
            count(Look::Ball),
            world.days,
            world.snow.len(),
        );
        if record != self.record {
            self.published = Some(record.clone());
            self.record = record;
        }
    }

    fn uniforms(&self, world: &World, frame: &Frame, t: f32, srgb: bool) -> Vec<u8> {
        let camera = Camera::at(world.framing, world.columns, world.rows, t);
        let cell = frame.width / world.columns;
        let mut out: Vec<f32> = camera.matrix.concat();
        out.extend([t, GAP / cell, RADIUS / cell, if srgb { 1.0 } else { 0.0 }]);
        out.extend([self.sky[0], self.sky[1], self.sky[2], 1.0]);
        out.extend([
            camera.per_cell[0],
            camera.per_cell[1],
            camera.per_cell[2],
            0.0,
        ]);
        out.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

fn bytes(instances: &[Instance], out: &mut Vec<u8>) {
    for i in instances {
        for v in [i.at[0], i.at[1], i.at[2], i.size, i.below, i.spin, i.boxed] {
            out.extend(v.to_le_bytes());
        }
        out.extend([i.rgb[0], i.rgb[1], i.rgb[2], 255]);
    }
}

impl Surface for TreeScene {
    fn reduced_motion(&mut self, reduce: bool) {
        self.reduce = reduce;
    }

    fn opaque(&self) -> bool {
        true
    }

    fn published(&mut self) -> Option<String> {
        self.published.take()
    }

    fn bind(&mut self, inputs: &[Value], _: Option<f64>) -> Result<(), SurfaceError> {
        let [scene, flat] = inputs else {
            return Err(SurfaceError(format!(
                "expected scene and flat, not {} inputs",
                inputs.len()
            )));
        };
        let Value::Bool(flat) = *flat else {
            return Err(SurfaceError("flat: expected a bool".into()));
        };
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.text {
            self.set_scene(scene)?;
        }
        self.flat = flat;
        Ok(())
    }

    fn render(
        &mut self,
        frame: &Frame,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) -> bool {
        let goal = if self.flat { 1.0 } else { 0.0 };
        let now = frame.now_ms;
        let period = if frame.period_ms > 0.0 {
            frame.period_ms
        } else {
            1000.0 / 60.0
        };
        let dt = ((now - self.last_ms.unwrap_or(now - period)) / 1000.0).clamp(0.0, 0.05) as f32;
        self.last_ms = Some(now);
        self.raw += (goal - self.raw) * (LERP_SPEED * dt).min(1.0);
        if self.reduce || (self.raw - goal).abs() < 0.001 {
            self.raw = goal;
        }
        let s = self.seconds(now);
        let timeline = self.world.as_ref().map(|w| w.timeline);
        let stage = timeline.map_or(Stage::Tree, |tl| tl.stage(s));
        let t = timeline
            .and_then(|tl| tl.camera(s))
            .unwrap_or_else(|| ease_in_out_cubic(self.raw));
        let mut settled = true;
        if let Some(world) = self.world.take() {
            settled = s >= world.snow_ends();
            let snow = match stage {
                Stage::Calendar | Stage::Highlight => "waiting",
                _ if settled => "settled",
                _ => "falling",
            };
            self.publish(&world, stage, snow);
            self.world = Some(world);
        }

        let mut drawn = [0u32; 3];
        let mut data = Vec::new();
        let uniforms = self.world.as_ref().map(|world| {
            let posed = world.pose(t, s);
            for (n, list) in [&posed.blocks, &posed.balls, &posed.stars]
                .into_iter()
                .enumerate()
            {
                bytes(list, &mut data);
                drawn[n] = list.len() as u32;
            }
            self.uniforms(world, frame, t, format.is_srgb())
        });

        if self.gpu.as_ref().map(|g| g.format) != Some(format) {
            self.gpu = Some(build(device, format));
        }
        let size = frame.pixels();
        let gpu = self.gpu.as_mut().unwrap();
        if gpu.targets.as_ref().map(|t| t.size) != Some(size) {
            gpu.targets = Some(targets(device, format, size));
        }
        if gpu.instances.as_ref().map_or(0, |b| b.size()) < data.len() as u64 {
            gpu.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tree pieces"),
                size: data.len() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = gpu.instances.as_ref().filter(|_| !data.is_empty()) {
            queue.write_buffer(buffer, 0, &data);
        }
        if let Some(uniforms) = &uniforms {
            queue.write_buffer(&gpu.uniform, 0, uniforms);
        }
        let gpu = self.gpu.as_ref().unwrap();
        let targets = gpu.targets.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tree scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if uniforms.is_some() {
            pass.set_bind_group(0, &gpu.group, &[]);
            pass.set_pipeline(&gpu.sky);
            pass.draw(0..3, 0..1);
            if let Some(instances) = &gpu.instances {
                pass.set_vertex_buffer(0, instances.slice(..));
                let mut first = 0;
                for (pipeline, vertices, count) in [
                    (&gpu.blocks, 36, drawn[0]),
                    (&gpu.balls, 6, drawn[1]),
                    (&gpu.stars, 60, drawn[2]),
                ] {
                    if count > 0 {
                        pass.set_pipeline(pipeline);
                        pass.draw(0..vertices, first..first + count);
                    }
                    first += count;
                }
            }
        }
        drop(pass);

        let moving = stage != Stage::Tree || self.raw != goal || !settled;
        if !moving {
            self.last_ms = None;
        }
        moving
    }
}

fn targets(device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32)) -> Targets {
    let texture = |label, format| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    Targets {
        size,
        color: texture("tree scene colour", format),
        depth: texture("tree scene depth", DEPTH),
    }
}

fn build(device: &wgpu::Device, format: wgpu::TextureFormat) -> Gpu {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tree scene"),
        source: wgpu::ShaderSource::Wgsl(include_str!("tree_scene.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tree scene"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tree scene"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Float32, 3 => Float32, 4 => Float32, 5 => Unorm8x4
    ];
    let instances = [Some(wgpu::VertexBufferLayout {
        array_stride: STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &attributes,
    })];
    let pipeline =
        |entry: &str, buffers: &[Option<wgpu::VertexBufferLayout>], cull, depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_vs")),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_fs")),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(depth),
                    depth_compare: Some(if depth {
                        wgpu::CompareFunction::Less
                    } else {
                        wgpu::CompareFunction::Always
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tree scene view"),
        size: UNIFORMS,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tree scene"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    Gpu {
        format,
        sky: pipeline("sky", &[], None, false),
        blocks: pipeline("block", &instances, Some(wgpu::Face::Back), true),
        balls: pipeline("ball", &instances, None, true),
        stars: pipeline("star", &instances, Some(wgpu::Face::Back), true),
        uniform,
        group,
        instances: None,
        targets: None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_is_valid_wgsl() {
        use exact_gpu::wgpu::naga;
        let module = naga::front::wgsl::parse_str(include_str!("tree_scene.wgsl"))
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(include_str!("tree_scene.wgsl"))));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}
