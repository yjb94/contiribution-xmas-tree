//! The contribution tree's GPU surface: the world (`world.rs`) seen through the camera
//! (`view.rs`). It opens on the intro (`intro.rs`), which turns the camera from the flat calendar
//! to the 3D view as the calendar rises into the sky, where it stays while the snow (`snow.rs`)
//! falls from the sky and settles; then it draws no more frames. Once the tree stands, a tap, or
//! Enter or Space, drops more snow from the sky. Asked for the flat view, the camera turns to it
//! and back over `TURN`, the world and its snow going on as they were.

use exact_gpu::{wgpu, Frame, InputEvent, PointerPhase, Surface, SurfaceError, Value};

use crate::draw::{self, Gpu};
use crate::intro::Stage;
use crate::scene::Scene;
use crate::snow::{Snowfall, GRAINS_PER_FLAKE, TICK};
use crate::view::{ease_in_out_cubic, Camera};
use crate::world::{Look, Posed, World};

/// The calendar's half gap and corner radius, in CSS pixels.
const GAP: f32 = 0.5;
const RADIUS: f32 = 2.0;
/// The tree has no fog: it starts past anything the orthographic view puts in depth.
const NO_FOG: [f32; 4] = [1e9, 2e9, 0.0, 0.0];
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
    /// Where the grid lies on the canvas, which reaches past it: its centre across and down and its
    /// width, as shares of the canvas's; the whole canvas until the app says.
    grid: [f32; 3],
    /// The stage, canvas size and placement of the last frame, for the taps that come between frames.
    stage: Stage,
    canvas: [f32; 2],
    placed: Placement,
    /// Taps waiting for the next frame to drop their snow: where on the canvas, in clip units, or
    /// None from the keyboard; how many have dropped; whether the last input asked for a frame.
    taps: Vec<Option<[f32; 2]>>,
    tapped: u64,
    changed: bool,
    record: String,
    published: Option<String>,
    gpu: Option<Gpu>,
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
            grid: [0.5, 0.5, 1.0],
            stage: Stage::Calendar,
            canvas: [0.0; 2],
            placed: Placement::WHOLE,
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
        let camera = self
            .placed
            .apply(Camera::at(world.framing, world.columns, world.rows, t));
        let cell = frame.width * self.placed.scale[0] / 2.0 / world.columns;
        let mut out: Vec<f32> = camera.matrix.concat();
        out.extend([t, GAP / cell, RADIUS / cell, if srgb { 1.0 } else { 0.0 }]);
        out.extend([self.sky[0], self.sky[1], self.sky[2], 1.0]);
        out.extend([
            camera.per_cell[0],
            camera.per_cell[1],
            camera.per_cell[2],
            0.0,
        ]);
        out.extend(NO_FOG);
        out.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// Where the grid's square of clip space, which the camera fills, lies on a canvas that reaches past
/// it: its centre and half size, in the canvas's clip units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    centre: [f32; 2],
    scale: [f32; 2],
}

impl Placement {
    const WHOLE: Placement = Placement {
        centre: [0.0; 2],
        scale: [1.0; 2],
    };

    /// The grid `[x, y, w]` (its centre across and down and its width, as shares of the canvas) of
    /// `columns` by `rows` square cells on a canvas `size` pixels across and down.
    fn new([x, y, w]: [f32; 3], size: [f32; 2], columns: f32, rows: f32) -> Placement {
        if w <= 0.0 || size[0] <= 0.0 || size[1] <= 0.0 {
            return Placement::WHOLE;
        }
        Placement {
            centre: [2.0 * x - 1.0, 1.0 - 2.0 * y],
            scale: [w, w * size[0] / size[1] * rows / columns],
        }
    }

    /// The camera, drawing into the grid's place on the canvas.
    fn apply(&self, mut camera: Camera) -> Camera {
        for c in 0..4 {
            for a in 0..2 {
                camera.matrix[c][a] *= self.scale[a];
            }
        }
        for a in 0..2 {
            camera.matrix[3][a] += self.centre[a];
            camera.per_cell[a] *= self.scale[a];
        }
        camera
    }

    /// The point in the grid's clip units that the canvas shows at `clip`.
    fn into_grid(&self, clip: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|a| (clip[a] - self.centre[a]) / self.scale[a])
    }
}

/// The snow's seed, from the scene, which the app made from its own.
fn seed(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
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
            } if self.canvas[0] > 0.0 => Some(Some(self.placed.into_grid([
                2.0 * x / self.canvas[0] - 1.0,
                1.0 - 2.0 * y / self.canvas[1],
            ]))),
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
        let [scene, flat, grid @ ..] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene, whether to view it flat and where the grid lies, not {} inputs",
                inputs.len()
            )));
        };
        let Value::Bool(flat) = *flat else {
            return Err(SurfaceError("flat: expected a bool".into()));
        };
        let [x, y, w] = grid else {
            return Err(SurfaceError(
                "grid: expected its centre across and down and its width".into(),
            ));
        };
        let share = |v, what| exact_gpu::json::number(v, what).map(|n| n as f32);
        self.grid = [
            share(x, "grid x")?,
            share(y, "grid y")?,
            share(w, "grid width")?,
        ];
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
        self.placed = self.world.as_ref().map_or(Placement::WHOLE, |w| {
            Placement::new(self.grid, self.canvas, w.columns, w.rows)
        });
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

        let mut posed = Posed::default();
        let uniforms = self.world.as_ref().map(|world| {
            posed = world.pose(t, s);
            if let Some(snow) = self.snow.as_ref().filter(|_| snowing >= 0.0) {
                let between = if self.reduce {
                    1.0
                } else {
                    (snowing / TICK).fract()
                };
                world.pose_snow(snow, between, &mut posed);
            }
            self.uniforms(world, frame, t, format.is_srgb())
        });
        draw::paint(
            &mut self.gpu,
            frame,
            device,
            queue,
            encoder,
            target,
            format,
            uniforms.as_deref(),
            [&posed.blocks, &posed.balls, &posed.stars],
        );

        stage != Stage::Tree || !settled || turning
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snow;

    #[test]
    fn asked_for_the_flat_view_the_camera_turns_there_and_back_and_the_world_goes_on() {
        let text = "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\nrow .l.\nrow lll\n";
        let bind = |scene: &mut TreeScene, flat: bool, at: f64| {
            scene
                .bind(
                    &[
                        Value::str(text),
                        Value::Bool(flat),
                        Value::Number(0.5),
                        Value::Number(0.5),
                        Value::Number(1.0),
                    ],
                    Some(at),
                )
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
    fn the_grid_lies_where_the_app_placed_it_on_a_canvas_that_reaches_past_it() {
        // A grid 40 cells by 55 as wide as a canvas 400 px by 900, its centre 405 px down: 550 px
        // high, from 130 px down to 680.
        let placed = Placement::new([0.5, 0.45, 1.0], [400.0, 900.0], 40.0, 55.0);
        let framing = crate::view::Framing {
            centre: [0.0; 2],
            zoom: 1.0,
        };
        let face = Camera::at(framing, 40.0, 55.0, 1.0);
        let camera = placed.apply(Camera::at(framing, 40.0, 55.0, 1.0));
        let px = |p| {
            let [x, y] = camera.project(p);
            [(x + 1.0) * 200.0, (1.0 - y) * 450.0]
        };
        for (corner, at) in [
            ([-20.0, 27.5, 0.0], [0.0, 130.0]),
            ([20.0, -27.5, 0.0], [400.0, 680.0]),
        ] {
            let [x, y] = px(corner);
            assert!(
                (x - at[0]).abs() < 1e-2 && (y - at[1]).abs() < 1e-2,
                "{corner:?} at {x}, {y}"
            );
            let back = placed.into_grid(camera.project(corner));
            let own = face.project(corner);
            assert!(
                (0..2).all(|a| (back[a] - own[a]).abs() < 1e-5),
                "a tap there"
            );
        }
        assert!(
            (camera.per_cell[1] * 450.0 - 10.0).abs() < 1e-3,
            "a cell is 10 px high"
        );
        assert_eq!(
            Placement::new([0.0, 0.0, 0.0], [400.0, 900.0], 40.0, 55.0),
            Placement::WHOLE,
            "the whole canvas until the app says"
        );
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
