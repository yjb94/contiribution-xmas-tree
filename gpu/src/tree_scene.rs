//! The contribution tree's GPU surface: the world (`world.rs`) seen through the camera
//! (`view.rs`). It opens on the intro (`intro.rs`), which turns the camera from the flat calendar
//! to the 3D view as the calendar rises into the sky, where it stays while the snow (`snow.rs`)
//! falls from the sky and settles; then it draws no more frames. Once the tree stands, a tap, or
//! Enter or Space, drops more snow from the sky. Asked for the flat view, the camera turns to it
//! and back over `TURN`, the world and its snow going on as they were.

use exact_gpu::{wgpu, Frame, InputEvent, PointerPhase, Surface, SurfaceError, Value};

use crate::intro::Stage;
use crate::scene::Scene;
use crate::snow::{Snowfall, GRAINS_PER_FLAKE, TICK};
use crate::view::{ease_in_out_cubic, Camera};
use crate::world::{Instance, Look, Posed, World};

/// The calendar's half gap and corner radius, in CSS pixels.
const GAP: f32 = 0.5;
const RADIUS: f32 = 2.0;
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const STRIDE: u64 = 44;
const UNIFORMS: u64 = 112;
/// Seconds the camera takes to turn between the 3D view and the flat one the app asks for. Back
/// from flat it waits `SHOWN`, while the app fades the canvas in over its boxes, so the turn
/// starts from the face that lies on them.
const TURN: f32 = 0.8;
const SHOWN: f32 = 0.3;

pub struct TreeScene {
    text: String,
    sky: [f32; 3],
    world: Option<World>,
    snow: Option<Snowfall>,
    /// What lay at rest when the snow last stopped: grains, and those on the tree.
    rested: (usize, usize),
    reduce: bool,
    /// When the intro began, on the frame clock.
    intro_from: Option<f64>,
    /// Whether the app asks for the flat view, and the turn toward it: where the last frame's view
    /// stood (0 the 3D view, 1 flat), where the turn began and when, on the frame clock.
    flat: bool,
    view: f32,
    turn_from: f32,
    turn_at: Option<f64>,
    /// The stage and canvas size of the last frame, for the taps that come between frames.
    stage: Stage,
    canvas: [f32; 2],
    /// Taps waiting for the next frame to drop their snow: where on the canvas, in clip units, or
    /// None from the keyboard; how many have dropped; whether the last input asked for a frame.
    taps: Vec<Option<[f32; 2]>>,
    tapped: u64,
    changed: bool,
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
            snow: None,
            rested: (0, 0),
            reduce: false,
            intro_from: None,
            flat: false,
            view: 0.0,
            turn_from: 0.0,
            turn_at: None,
            stage: Stage::Calendar,
            canvas: [0.0; 2],
            taps: Vec::new(),
            tapped: 0,
            changed: false,
            record: String::new(),
            published: None,
            gpu: None,
        }
    }

    fn set_scene(&mut self, text: String) -> Result<(), SurfaceError> {
        let scene = Scene::parse(&text).map_err(SurfaceError)?;
        self.sky = scene.sky.map(|v| v as f32 / 255.0);
        let world = World::new(&scene, seed(&text));
        self.snow = Some(world.snowfall());
        self.world = Some(world);
        self.rested = (0, 0);
        self.intro_from = None;
        self.stage = Stage::Calendar;
        self.taps.clear();
        self.tapped = 0;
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

    /// The view at `now`, turning from where the last change of view found it; a person who would
    /// rather not watch it turn sees it there at once, as does a scene that opens flat.
    fn view_at(&mut self, now: f64) -> f32 {
        let to = if self.flat { 1.0 } else { 0.0 };
        let at = *self.turn_at.get_or_insert(now);
        let wait = if self.flat { 0.0 } else { SHOWN };
        let k = if self.reduce {
            1.0
        } else {
            ((((now - at) / 1000.0) as f32 - wait) / TURN).clamp(0.0, 1.0)
        };
        self.view = self.turn_from + (to - self.turn_from) * ease_in_out_cubic(k);
        self.view
    }

    /// Brings the snow to `snowing` seconds on its clock and lets the taps since the last frame drop
    /// theirs there; whether it has stopped. No frame comes while the snow rests, so its clock is
    /// caught up first: a tap's flakes start when it came, not when the snow last moved.
    fn snow_to(&mut self, snowing: f32) -> bool {
        let Some(snow) = self.snow.as_mut() else {
            return true;
        };
        if !self.reduce && snowing >= 0.0 && snow.stopped() {
            snow.advance((snowing / TICK) as u32);
        }
        if let Some(world) = self.world.as_ref() {
            for tap in self.taps.drain(..) {
                for flake in world.dropped(snow, tap, self.tapped, snow.seconds()) {
                    snow.add(flake);
                }
                self.tapped += 1;
            }
        }
        if self.reduce {
            snow.settle();
        } else if snowing >= 0.0 {
            snow.advance((snowing / TICK) as u32);
        }
        let settled = snow.stopped();
        if settled && self.rested.0 != snow.grain_count() {
            self.rested = (snow.grain_count(), snow.perched());
        }
        settled
    }

    /// The record the app reads as `exactSurface("tree_scene")`, kept for when it changes. The
    /// grains are counted when the snow stops, so the record does not change every frame.
    fn publish(&mut self, world: &World, stage: Stage, snow: &str, view: &str) {
        let count = |look| world.pieces.iter().filter(|p| p.look == look).count();
        let record = format!(
            "{{\"stage\":\"{}\",\"blocks\":{},\"ornaments\":{},\"days\":{},\"flakes\":{},\"dropped\":{},\"grains\":{},\"perched\":{},\"split\":{},\"snow\":\"{snow}\",\"view\":\"{view}\"}}",
            stage.name(),
            count(Look::Block),
            count(Look::Ball),
            world.days,
            world.snow.len(),
            self.snow.as_ref().map_or(0, |s| s.flake_count() - world.snow.len()),
            self.rested.0,
            self.rested.1,
            GRAINS_PER_FLAKE,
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

/// The snow's seed, from the scene, which the app made from its own.
fn seed(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

fn bytes(instances: &[Instance], out: &mut Vec<u8>) {
    for i in instances {
        for v in [i.at[0], i.at[1], i.at[2], i.size, i.below, i.spin, i.boxed] {
            out.extend(v.to_le_bytes());
        }
        out.extend([i.rgb[0], i.rgb[1], i.rgb[2], 255]);
        for v in [i.tilt[0], i.tilt[1], i.thick] {
            out.extend(v.to_le_bytes());
        }
    }
}

impl Surface for TreeScene {
    fn reduced_motion(&mut self, reduce: bool) {
        self.reduce = reduce;
    }

    fn opaque(&self) -> bool {
        true
    }

    fn wants_input(&self) -> bool {
        true
    }

    /// A tap or Enter or Space once the tree stands drops snow at the next frame; during the intro
    /// it does nothing and asks for no frame.
    fn input(&mut self, event: &InputEvent) {
        let tap = match event {
            InputEvent::Pointer {
                phase: PointerPhase::Down,
                x,
                y,
                ..
            } if self.canvas[0] > 0.0 => Some(Some([
                2.0 * x / self.canvas[0] - 1.0,
                1.0 - 2.0 * y / self.canvas[1],
            ])),
            InputEvent::Key {
                code,
                down: true,
                repeat: false,
                ..
            } if matches!(code.as_str(), "Enter" | "NumpadEnter" | "Space") => Some(None),
            _ => None,
        };
        self.changed = tap.is_some() && self.stage == Stage::Tree && self.snow.is_some();
        if let Some(tap) = tap.filter(|_| self.changed) {
            self.taps.push(tap);
        }
    }

    fn input_changed(&self) -> bool {
        self.changed
    }

    fn published(&mut self) -> Option<String> {
        self.published.take()
    }

    fn bind(&mut self, inputs: &[Value], at_ms: Option<f64>) -> Result<(), SurfaceError> {
        let [scene, flat] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene and whether to view it flat, not {} inputs",
                inputs.len()
            )));
        };
        let Value::Bool(flat) = *flat else {
            return Err(SurfaceError("flat: expected a bool".into()));
        };
        let opening = self.text.is_empty();
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.text {
            self.set_scene(scene)?;
        }
        if flat != self.flat || opening {
            self.flat = flat;
            self.turn_from = if opening && flat { 1.0 } else { self.view };
            self.turn_at = at_ms;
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
        let s = self.seconds(frame.now_ms);
        let timeline = self.world.as_ref().map(|w| w.timeline);
        let stage = timeline.map_or(Stage::Tree, |tl| tl.stage(s));
        let view = self.view_at(frame.now_ms);
        let turning = view != if self.flat { 1.0 } else { 0.0 };
        let t = timeline.and_then(|tl| tl.camera(s)).unwrap_or(0.0);
        let t = t + (1.0 - t) * view;
        let snowing = timeline.map_or(0.0, |tl| tl.snowing(s));
        self.stage = stage;
        self.canvas = [frame.width, frame.height];
        let settled = self.snow_to(snowing);
        if let Some(world) = self.world.take() {
            let snow = match stage {
                Stage::Calendar | Stage::Highlight => "waiting",
                _ if settled => "settled",
                _ => "falling",
            };
            let view = match view {
                0.0 => "3d",
                1.0 => "flat",
                _ => "turning",
            };
            self.publish(&world, stage, snow, view);
            self.world = Some(world);
        }

        let mut drawn = [0u32; 3];
        let mut data = Vec::new();
        let uniforms = self.world.as_ref().map(|world| {
            let mut posed: Posed = world.pose(t, s);
            if let Some(snow) = self.snow.as_ref().filter(|_| snowing >= 0.0) {
                let between = if self.reduce {
                    1.0
                } else {
                    (snowing / TICK).fract()
                };
                world.pose_snow(snow, between, &mut posed);
            }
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

        stage != Stage::Tree || !settled || turning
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
    use super::*;
    use crate::snow;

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

    #[test]
    fn asked_for_the_flat_view_the_camera_turns_there_and_back_and_the_world_goes_on() {
        let text = "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\nrow .l.\nrow lll\n";
        let bind = |scene: &mut TreeScene, flat: bool, at: f64| {
            scene
                .bind(&[Value::str(text), Value::Bool(flat)], Some(at))
                .unwrap()
        };
        let mut scene = TreeScene::new();
        bind(&mut scene, false, 0.0);
        let world = scene.world.as_ref().map(|w| w.days);
        assert_eq!(scene.view_at(5000.0), 0.0, "it opens on the 3D view");
        bind(&mut scene, true, 5000.0);
        let half = scene.view_at(5400.0);
        assert!(
            half > 0.0 && half < 1.0,
            "half way through the turn, {half}"
        );
        assert_eq!(scene.view_at(5800.0), 1.0, "flat once the turn is done");
        assert_eq!(scene.world.as_ref().map(|w| w.days), world);
        bind(&mut scene, false, 6000.0);
        assert_eq!(
            scene.view_at(6300.0),
            1.0,
            "the turn back waits for the canvas to show"
        );
        assert_eq!(scene.view_at(7100.0), 0.0);

        let mut opened_flat = TreeScene::new();
        bind(&mut opened_flat, true, 0.0);
        assert_eq!(
            opened_flat.view_at(0.0),
            1.0,
            "a scene that opens flat does not turn"
        );
        let mut still = TreeScene::new();
        still.reduced_motion(true);
        bind(&mut still, false, 0.0);
        bind(&mut still, true, 100.0);
        assert_eq!(still.view_at(100.0), 1.0, "no turn under Reduce Motion");
    }

    #[test]
    fn a_tap_after_the_snow_has_rested_a_while_drops_its_flakes_where_it_came() {
        let mut scene = TreeScene::new();
        let text = "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\npaint t trunk 884400\n\
                    row .....\nrow .....\nrow ..l..\nrow .lll.\nrow lllll\nrow ..t..\n";
        scene.set_scene(text.to_string()).unwrap();
        assert!(scene.snow_to(30.0), "the year's snow is down");
        let rested = scene.snow.as_ref().unwrap().seconds();
        // Nothing draws while it rests; then a tap comes in the open sky ten seconds on.
        scene.taps.push(Some([-0.8, 0.6]));
        assert!(!scene.snow_to(40.0), "it falls again");
        let snow = scene.snow.as_ref().unwrap();
        assert!(snow.seconds() >= 40.0 - TICK && rested < 31.0);
        let tapped = scene
            .world
            .as_ref()
            .unwrap()
            .dropped(snow, Some([-0.8, 0.6]), 0, 40.0);
        let first: Vec<_> = snow.falling(1.0).collect();
        assert!(!first.is_empty(), "the first of them is in the air");
        let top = |at: [f32; 3], f: &snow::Flake| (at[1] - f.at[1]).abs() < 1.5;
        assert!(
            first.iter().all(|p| tapped.iter().any(|f| top(p.at, f))),
            "where the tap was, not fallen ten seconds"
        );
    }
}
