//! What both scenes draw with (`tree_scene.wgsl`): the sky, then blocks, balls and stars from one
//! list of instances. The pipelines are built once for each device and target format and shared,
//! so the tree's scene finds them compiled when the home's scene has drawn first. Each canvas keeps
//! its own uniforms, instances and targets.

use std::cell::RefCell;
use std::rc::Rc;

use exact_gpu::{wgpu, Frame};

use crate::world::Instance;

const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const STRIDE: u64 = 44;
/// The view: its matrix, then four vectors (`View` in the shader).
pub const UNIFORMS: u64 = 128;

struct Pipelines {
    layout: wgpu::BindGroupLayout,
    sky: wgpu::RenderPipeline,
    blocks: wgpu::RenderPipeline,
    balls: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
}

thread_local! {
    /// The pipelines for each target format, with the device they were built on.
    static BUILT: RefCell<Vec<(wgpu::Device, wgpu::TextureFormat, Rc<Pipelines>)>> =
        const { RefCell::new(Vec::new()) };
}

/// The pipelines for `format` on `device`, built the first time either scene asks.
fn pipelines(device: &wgpu::Device, format: wgpu::TextureFormat) -> Rc<Pipelines> {
    BUILT.with(|built| {
        let mut built = built.borrow_mut();
        if let Some((_, _, p)) = built.iter().find(|(d, f, _)| d == device && *f == format) {
            return p.clone();
        }
        let p = Rc::new(build(device, format));
        built.retain(|(_, f, _)| *f != format);
        built.push((device.clone(), format, p.clone()));
        p
    })
}

/// One canvas's buffers and targets.
pub struct Gpu {
    format: wgpu::TextureFormat,
    pipelines: Rc<Pipelines>,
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

/// Draws the sky and the blocks, balls and stars in `lists` with the view in `uniforms` into
/// `target`; with no view, the frame is cleared.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    gpu: &mut Option<Gpu>,
    frame: &Frame,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    format: wgpu::TextureFormat,
    uniforms: Option<&[u8]>,
    lists: [&[Instance]; 3],
) {
    if gpu.as_ref().map(|g| g.format) != Some(format) {
        *gpu = Some(Gpu::new(device, format));
    }
    let gpu = gpu.as_mut().unwrap();
    let size = frame.pixels();
    if gpu.targets.as_ref().map(|t| t.size) != Some(size) {
        gpu.targets = Some(targets(device, format, size));
    }
    let mut data = Vec::new();
    for list in lists {
        bytes(list, &mut data);
    }
    if gpu.instances.as_ref().map_or(0, |b| b.size()) < data.len() as u64 {
        gpu.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene pieces"),
            size: data.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buffer) = gpu.instances.as_ref().filter(|_| !data.is_empty()) {
        queue.write_buffer(buffer, 0, &data);
    }
    if let Some(uniforms) = uniforms {
        queue.write_buffer(&gpu.uniform, 0, uniforms);
    }
    let targets = gpu.targets.as_ref().unwrap();
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene"),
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
    if uniforms.is_none() {
        return;
    }
    let p = &gpu.pipelines;
    pass.set_bind_group(0, &gpu.group, &[]);
    pass.set_pipeline(&p.sky);
    pass.draw(0..3, 0..1);
    let Some(instances) = &gpu.instances else {
        return;
    };
    pass.set_vertex_buffer(0, instances.slice(..));
    let mut first = 0;
    for (pipeline, vertices, list) in [
        (&p.blocks, 36, lists[0]),
        (&p.balls, 6, lists[1]),
        (&p.stars, 60, lists[2]),
    ] {
        let count = list.len() as u32;
        if count > 0 {
            pass.set_pipeline(pipeline);
            pass.draw(0..vertices, first..first + count);
        }
        first += count;
    }
}

fn bytes(instances: &[Instance], out: &mut Vec<u8>) {
    for i in instances {
        for v in [i.at[0], i.at[1], i.at[2], i.size, i.below, i.spin, i.boxed] {
            out.extend(v.to_le_bytes());
        }
        out.extend([i.rgb[0], i.rgb[1], i.rgb[2], if i.snow { 0 } else { 255 }]);
        for v in [i.tilt[0], i.tilt[1], i.thick] {
            out.extend(v.to_le_bytes());
        }
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Gpu {
        let pipelines = pipelines(device, format);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene view"),
            size: UNIFORMS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &pipelines.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Gpu {
            format,
            pipelines,
            uniform,
            group,
            instances: None,
            targets: None,
        }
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
        color: texture("scene colour", format),
        depth: texture("scene depth", DEPTH),
    }
}

fn build(device: &wgpu::Device, format: wgpu::TextureFormat) -> Pipelines {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene"),
        source: wgpu::ShaderSource::Wgsl(include_str!("tree_scene.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene"),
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
        label: Some("scene"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Float32, 3 => Float32, 4 => Float32, 5 => Unorm8x4,
        6 => Float32x2, 7 => Float32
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
    Pipelines {
        sky: pipeline("sky", &[], None, false),
        blocks: pipeline("block", &instances, Some(wgpu::Face::Back), true),
        balls: pipeline("ball", &instances, None, true),
        stars: pipeline("star", &instances, Some(wgpu::Face::Back), true),
        layout,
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
