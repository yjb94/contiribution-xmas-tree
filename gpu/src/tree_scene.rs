//! The contribution tree as blocks. Each row of the pixel tree turns about the trunk's column:
//! a cell `dx` columns from it stacks `sqrt(r² - dx²)` blocks of its colour in front and behind,
//! `r` being the row's farthest cell. The flat view squashes that depth to nothing and looks
//! straight on, so every block lands on its own cell at its own colour.

use exact_gpu::{wgpu, Frame, Surface, SurfaceError, Value};

/// How fast the view chases the flat target, per second.
const LERP_SPEED: f64 = 4.0;
const YAW: f32 = 0.62;
const PITCH: f32 = 0.42;
/// Cells kept clear beside and below the tree in the 3D view, and above it.
const SIDE: f32 = 1.0;
const ABOVE: f32 = 2.0;
/// The box grid's half gap and corner radius, in CSS pixels.
const GAP: f32 = 0.5;
const RADIUS: f32 = 2.0;
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const STRIDE: u64 = 16;

pub struct TreeScene {
    scene: String,
    columns: f32,
    rows: f32,
    blocks: Vec<u8>,
    sky: [f32; 3],
    centre: [f32; 2],
    zoom: f32,
    flat: bool,
    raw: f64,
    reduce: bool,
    bound: bool,
    last_ms: Option<f64>,
    upload: bool,
    published: Option<String>,
    gpu: Option<Gpu>,
}

struct Gpu {
    format: wgpu::TextureFormat,
    sky: wgpu::RenderPipeline,
    blocks: wgpu::RenderPipeline,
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
            scene: String::new(),
            columns: 1.0,
            rows: 1.0,
            blocks: Vec::new(),
            sky: [0.0; 3],
            centre: [0.0; 2],
            zoom: 1.0,
            flat: false,
            raw: 0.0,
            reduce: false,
            bound: false,
            last_ms: None,
            upload: true,
            published: None,
            gpu: None,
        }
    }

    fn set_scene(&mut self, scene: String) -> Result<(), SurfaceError> {
        let grid = parse(&scene)?;
        self.rows = grid.len().max(1) as f32;
        self.columns = grid.first().map_or(1, Vec::len).max(1) as f32;
        let centres = blocks(&grid);
        self.blocks = centres
            .iter()
            .flat_map(|(at, rgb)| {
                let mut b = [0u8; STRIDE as usize];
                for (i, v) in at.iter().enumerate() {
                    b[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
                }
                b[12..15].copy_from_slice(rgb);
                b[15] = 255;
                b
            })
            .collect();
        (self.centre, self.zoom) = self.fit(centres.iter().map(|(at, _)| *at));
        self.scene = scene;
        self.upload = true;
        self.published = Some(format!("{{\"blocks\":{}}}", centres.len()));
        Ok(())
    }

    /// The 3D view's centre and zoom: the tree, turned, as large as the flat view draws it,
    /// smaller if it would not fit, standing on the canvas's bottom edge.
    fn fit(&self, centres: impl Iterator<Item = [f32; 3]>) -> ([f32; 2], f32) {
        let r = turn(YAW, PITCH);
        let reach = [0, 1].map(|row| 0.5 * (r[row][0].abs() + r[row][1].abs() + r[row][2].abs()));
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for c in centres {
            for row in 0..2 {
                let v = r[row][0] * c[0] + r[row][1] * c[1] + r[row][2] * c[2];
                lo[row] = lo[row].min(v - reach[row]);
                hi[row] = hi[row].max(v + reach[row]);
            }
        }
        if lo[0] > hi[0] {
            return ([0.0; 2], 1.0);
        }
        let zoom = 1f32
            .min((self.columns - 2.0 * SIDE) / (hi[0] - lo[0]))
            .min((self.rows - SIDE - ABOVE) / (hi[1] - lo[1]));
        let x = (lo[0] + hi[0]) / 2.0;
        let y = lo[1] + (self.rows / 2.0 - SIDE) / zoom;
        ([x, y], zoom)
    }

    fn progress(&self) -> f32 {
        ease_in_out_cubic(self.raw) as f32
    }

    fn uniforms(&self, frame: &Frame, (w, h): (u32, u32), srgb: bool) -> Vec<u8> {
        let t = self.progress();
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let r = turn(mix(YAW, 0.0), mix(PITCH, 0.0));
        let depth = 1.0 - t;
        let zoom = mix(self.zoom, 1.0);
        let centre = [mix(self.centre[0], 0.0), mix(self.centre[1], 0.0)];
        let half = [self.columns / 2.0, self.rows / 2.0];
        // Rows of world to clip: turn, squash depth, frame, then near is small depth.
        let row =
            |i: usize, scale: f32| [r[i][0] * scale, r[i][1] * scale, r[i][2] * depth * scale];
        let x = row(0, zoom / half[0]);
        let y = row(1, zoom / half[1]);
        let z = row(2, -0.01);
        let columns = [
            [x[0], y[0], z[0], 0.0],
            [x[1], y[1], z[1], 0.0],
            [x[2], y[2], z[2], 0.0],
            [
                -centre[0] * zoom / half[0],
                -centre[1] * zoom / half[1],
                0.5,
                1.0,
            ],
        ];
        let cell = frame.width / self.columns;
        let mut out: Vec<f32> = columns.concat();
        out.extend([t, GAP / cell, RADIUS / cell, if srgb { 1.0 } else { 0.0 }]);
        out.extend([self.sky[0], self.sky[1], self.sky[2], 1.0]);
        out.extend([self.columns, self.rows, w as f32, h as f32]);
        out.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// A turn about the vertical axis by `yaw`, which brings the right side round, then a tilt by
/// `pitch` that shows the tops: the rows of the matrix taking world to view.
fn turn(yaw: f32, pitch: f32) -> [[f32; 3]; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    [
        [cy, 0.0, -sy],
        [-sp * sy, cp, -sp * cy],
        [cp * sy, sp, cp * cy],
    ]
}

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// The scene's rows of `rrggbb` cells, `......` for the sky.
fn parse(scene: &str) -> Result<Vec<Vec<Option<[u8; 3]>>>, SurfaceError> {
    let rows: Vec<Vec<Option<[u8; 3]>>> = scene
        .split('\n')
        .map(|line| {
            if line.len() % 6 != 0 || !line.is_ascii() {
                return Err(SurfaceError(format!(
                    "scene: a row of {} characters",
                    line.len()
                )));
            }
            (0..line.len() / 6)
                .map(|i| cell(&line[6 * i..6 * i + 6]))
                .collect()
        })
        .collect::<Result<_, _>>()?;
    if rows.iter().any(|r| r.len() != rows[0].len()) {
        return Err(SurfaceError("scene: rows of different lengths".into()));
    }
    Ok(rows)
}

fn cell(text: &str) -> Result<Option<[u8; 3]>, SurfaceError> {
    if text == "......" {
        return Ok(None);
    }
    rgb(text).map(Some)
}

fn rgb(text: &str) -> Result<[u8; 3], SurfaceError> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    let v = u32::from_str_radix(hex, 16)
        .ok()
        .filter(|_| hex.len() == 6)
        .ok_or_else(|| SurfaceError(format!("{text:?} is not a colour")))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Every block's centre (x right, y up, z toward the viewer, in cells from the grid's centre)
/// and colour.
fn blocks(grid: &[Vec<Option<[u8; 3]>>]) -> Vec<([f32; 3], [u8; 3])> {
    let rows = grid.len() as f32;
    let columns = grid.first().map_or(0, Vec::len);
    // drawTree in app.ts stands the trunk and centres every row on this column.
    let axis = (columns / 2) as i32;
    let mut out = Vec::new();
    for (y, row) in grid.iter().enumerate() {
        let reach = row
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_some())
            .map(|(x, _)| (x as i32 - axis).abs())
            .max()
            .unwrap_or(0);
        for (x, c) in row.iter().enumerate() {
            let Some(rgb) = c else { continue };
            let dx = x as i32 - axis;
            let deep = ((reach * reach - dx * dx) as f32).sqrt().floor() as i32;
            let at = [
                x as f32 + 0.5 - columns as f32 / 2.0,
                rows / 2.0 - y as f32 - 0.5,
            ];
            for z in -deep..=deep {
                out.push(([at[0], at[1], z as f32], *rgb));
            }
        }
    }
    out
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
        let [scene, sky, flat] = inputs else {
            return Err(SurfaceError(format!(
                "expected scene, sky and flat, not {} inputs",
                inputs.len()
            )));
        };
        let Value::Bool(flat) = *flat else {
            return Err(SurfaceError("flat: expected a bool".into()));
        };
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.scene {
            self.set_scene(scene)?;
        }
        self.sky = rgb(&exact_gpu::json::text(sky, "sky")?)?.map(|v| v as f32 / 255.0);
        self.flat = flat;
        // A canvas made in a view starts there rather than turning into it.
        if !self.bound {
            self.raw = if flat { 1.0 } else { 0.0 };
            self.bound = true;
        }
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
        let dt = ((now - self.last_ms.unwrap_or(now - period)) / 1000.0).clamp(0.0, 0.05);
        self.last_ms = Some(now);
        self.raw += (goal - self.raw) * (LERP_SPEED * dt).min(1.0);
        if self.reduce || (self.raw - goal).abs() < 0.001 {
            self.raw = goal;
        }

        if self.gpu.as_ref().map(|g| g.format) != Some(format) {
            self.gpu = Some(build(device, format));
            self.upload = true;
        }
        let gpu = self.gpu.as_mut().unwrap();
        let size = frame.pixels();
        if gpu.targets.as_ref().map(|t| t.size) != Some(size) {
            gpu.targets = Some(targets(device, format, size));
        }
        if self.upload {
            gpu.instances = (!self.blocks.is_empty()).then(|| {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("tree blocks"),
                    size: self.blocks.len() as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buffer, 0, &self.blocks);
                buffer
            });
            self.upload = false;
        }
        let gpu = self.gpu.as_ref().unwrap();
        queue.write_buffer(
            &gpu.uniform,
            0,
            &self.uniforms(frame, size, format.is_srgb()),
        );
        let t = gpu.targets.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tree scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.color,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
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
        pass.set_bind_group(0, &gpu.group, &[]);
        pass.set_pipeline(&gpu.sky);
        pass.draw(0..3, 0..1);
        if let Some(instances) = &gpu.instances {
            pass.set_pipeline(&gpu.blocks);
            pass.set_vertex_buffer(0, instances.slice(..));
            pass.draw(0..36, 0..(self.blocks.len() as u64 / STRIDE) as u32);
        }
        drop(pass);

        let moving = self.raw != goal;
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
    let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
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
    let blocks = pipeline(
        "block",
        &[Some(wgpu::VertexBufferLayout {
            array_stride: STRIDE,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        })],
        Some(wgpu::Face::Back),
        true,
    );
    let sky = pipeline("sky", &[], None, false);
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tree scene view"),
        size: 112,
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
        sky,
        blocks,
        uniform,
        group,
        instances: None,
        targets: None,
    }
}
