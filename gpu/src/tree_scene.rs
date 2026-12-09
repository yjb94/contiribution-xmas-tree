//! The contribution tree's GPU surface: the world (`world.rs`) seen through the camera
//! (`view.rs`). It opens on the intro (`intro.rs`): the calendar lays itself down while the app
//! waits for GitHub, its days pop once the answer comes, and the camera turns from the flat calendar
//! to the 3D view as the calendar rises into the sky, where it stays while the snow (`snow.rs`)
//! falls from the sky and settles. Once the star is in, the string of lights round the tree
//! (`lights.rs`) comes on bulb by bulb; when the lights and the snow are still it draws no more
//! frames. Once the tree stands, a tap, or
//! Enter or Space, drops more snow from the sky. Asked for the flat view, the camera turns to it
//! and back over `TURN`, the world and its snow going on as they were.

use exact_gpu::{wgpu, Frame, InputEvent, PointerPhase, Surface, SurfaceError, Value};

use crate::draw::{self, Gpu};
use crate::home::{INSET, RADIUS};
use crate::intro::{Pixels, Stage};
use crate::scene::{Rgb, Scene};
use crate::snow::{Snowfall, GRAINS_PER_FLAKE, TICK};
use crate::view::{ease_in_out_cubic, Camera};
use crate::world::{Look, Posed, World, DROPS, DROP_EVERY};

/// The tree has no fog: it starts past anything the orthographic view puts in depth.
const NO_FOG: [f32; 4] = [1e9, 2e9, 0.0, 0.0];
/// Seconds the camera takes to turn between the 3D view and the flat one the app asks for. Back
/// from flat it waits `SHOWN`, while the app fades the canvas in over its boxes, so the turn
/// starts from the face that lies on them.
const TURN: f32 = 0.8;
const SHOWN: f32 = 0.3;
/// How far the bar ends above the grid's centre, in grid widths, until the app says.
const UNDER_BAR: f64 = 0.67;

pub struct TreeScene {
    text: String,
    sky: [Rgb; 2],
    world: Option<World>,
    snow: Option<Snowfall>,
    /// What lay at rest when the snow last stopped: grains, and those on the tree.
    rested: (usize, usize),
    reduce: bool,
    /// When the intro began, on the frame clock, and when GitHub answered, if the world waits to
    /// hear it: then, or at the next frame.
    intro_from: Option<f64>,
    answered: Option<Option<f64>>,
    /// Whether the app asks for the flat view, and the turn toward it: where the last frame's view
    /// stood (0 the 3D view, 1 flat), where the turn began and when, on the frame clock.
    flat: bool,
    view: f32,
    turn_from: f32,
    turn_at: Option<f64>,
    /// Where the grid lies on the canvas, which reaches past it: its centre across and down and its
    /// width, as shares of the canvas's; the whole canvas until the app says.
    grid: [f32; 3],
    /// How far the app's bar ends above the grid's centre, in grid widths: the sky lies right under it.
    /// The app measures it again as the bar settles, so the sky follows the latest until it lifts, and
    /// the record says which it was laid under.
    under_bar: f64,
    sky_under: f64,
    /// Where the grid lies on the canvas in device pixels as the last frame found it, which lays the
    /// calendar on whole pixels; the world was laid on `laid_on`.
    pixels: Option<Pixels>,
    laid_on: Option<Pixels>,
    /// The stage, canvas size and placement of the last frame, for the taps that come between frames.
    stage: Stage,
    canvas: [f32; 2],
    placed: Placement,
    /// The presses letting snow fall or about to, how many there have been, and whether the last
    /// input asked for a frame.
    presses: Vec<Press>,
    pressed: u64,
    changed: bool,
    record: String,
    published: Option<String>,
    gpu: Option<Gpu>,
}

impl TreeScene {
    pub fn new() -> Self {
        TreeScene {
            text: String::new(),
            sky: [[0; 3]; 2],
            world: None,
            snow: None,
            rested: (0, 0),
            reduce: false,
            intro_from: None,
            answered: None,
            flat: false,
            view: 0.0,
            turn_from: 0.0,
            turn_at: None,
            grid: [0.5, 0.5, 1.0],
            under_bar: UNDER_BAR,
            sky_under: UNDER_BAR,
            pixels: None,
            laid_on: None,
            stage: Stage::Calendar,
            canvas: [0.0; 2],
            placed: Placement::WHOLE,
            presses: Vec::new(),
            pressed: 0,
            changed: false,
            record: String::new(),
            published: None,
            gpu: None,
        }
    }

    /// The scene the app drew, which came `at_ms` on the frame clock if it says. A tree that the
    /// calendar was waiting for goes on with the intro from there; any other scene starts it over.
    fn set_scene(&mut self, text: String, at_ms: Option<f64>) -> Result<(), SurfaceError> {
        let scene = Scene::parse(&text).map_err(SurfaceError)?;
        self.sky = scene.sky;
        // The grid is as many cells down as across times this, on the canvas as in the world.
        let tall = scene.rows as f32 / scene.columns.max(1) as f32;
        let world = World::laid(
            &scene,
            seed(&text),
            2.0 * self.under_bar as f32 / tall,
            self.pixels,
        );
        self.sky_under = self.under_bar;
        self.laid_on = self.pixels;
        let waited = self.world.as_ref().is_some_and(|w| w.waiting);
        if !waited {
            self.intro_from = None;
            self.stage = Stage::Calendar;
        }
        self.answered = (!world.waiting).then_some(if waited { at_ms } else { None });
        self.snow = Some(world.snowfall());
        self.world = Some(world);
        self.rested = (0, 0);
        self.presses.clear();
        self.pressed = 0;
        self.text = text;
        Ok(())
    }

    /// The calendar and the sky laid again on the canvas as it is now and under the bar where it
    /// ends now, with the intro where it was: only before the calendar lifts, as no snow has fallen
    /// and no tap has come yet.
    fn relay(&mut self) -> Result<(), SurfaceError> {
        let Some(old) = self.world.as_ref() else {
            return Ok(());
        };
        if !old.waiting && !matches!(self.stage, Stage::Calendar | Stage::Highlight) {
            return Ok(());
        }
        let scene = Scene::parse(&self.text).map_err(SurfaceError)?;
        let tall = scene.rows as f32 / scene.columns.max(1) as f32;
        let mut world = World::laid(
            &scene,
            seed(&self.text),
            2.0 * self.under_bar as f32 / tall,
            self.pixels,
        );
        world.timeline = old.timeline;
        self.snow = Some(world.snowfall());
        self.world = Some(world);
        self.sky_under = self.under_bar;
        self.laid_on = self.pixels;
        self.changed = true;
        Ok(())
    }

    /// The bar's place the sky was laid under, in thousandths of the grid's width, as the record says.
    fn record_sky(&self) -> f64 {
        (self.sky_under * 1000.0).round()
    }

    /// Seconds into the intro; it is over already for someone who'd rather not watch it. The world
    /// hears GitHub's answer here, at the seconds it came.
    fn seconds(&mut self, now: f64) -> f32 {
        let from = *self.intro_from.get_or_insert(now);
        if let Some(at) = self.answered.take() {
            let answered = ((at.unwrap_or(now) - from) / 1000.0) as f32;
            if let Some(world) = self.world.as_mut() {
                world.timeline.answer(answered);
            }
        }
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

    /// Brings the snow to `snowing` seconds on its clock, `now` on the frame clock, and lets the
    /// presses drop theirs there; whether it has stopped. No frame comes while the snow rests, so
    /// its clock is caught up first: a press's flakes start when it came, not when the snow last
    /// moved. A press lets its first `DROPS` go from its first frame, `DROP_EVERY` apart, and one
    /// more as often while it is held, where it is held then. Once the snow is full, a held press
    /// lets no more go and is over.
    fn snow_to(&mut self, now: f64, snowing: f32) -> bool {
        let view = self.view;
        let Some(snow) = self.snow.as_mut() else {
            return true;
        };
        if !self.reduce && snowing >= 0.0 && snow.stopped() {
            snow.advance((snowing / TICK) as u32);
        }
        if let Some(world) = self.world.as_ref() {
            for press in &mut self.presses {
                let (began, from) = *press.began.get_or_insert((now, snow.seconds()));
                let due = if press.held {
                    let every = f64::from(DROP_EVERY) * 1000.0;
                    DROPS.max(((now - began) / every) as usize + 1)
                } else {
                    DROPS
                };
                while press.sent < due {
                    let k = press.sent;
                    let at = (from + k as f32 * DROP_EVERY).max(snow.seconds());
                    press.sent += 1;
                    if !snow.add(world.drop(snow, press.clip, view, press.n, k, at)) {
                        press.held = false;
                        break;
                    }
                }
            }
            self.presses.retain(|p| p.held);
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
        // The calendar's first square's top left corner, as shares of the canvas's width and
        // height, in ten-thousandths: the app's caption stands on it.
        let [x, y, w] = self.grid;
        let cell = w / world.columns;
        let tall = if self.canvas[1] > 0.0 {
            self.canvas[0] / self.canvas[1]
        } else {
            1.0
        };
        let left = ((x + world.corner[0] * cell) * 10000.0).round();
        let top = ((y - world.corner[1] * cell * tall) * 10000.0).round();
        let record = format!(
            "{{\"stage\":\"{}\",\"sky\":{},\"left\":{},\"top\":{},\"blocks\":{},\"ornaments\":{},\"lights\":{},\"days\":{},\"flakes\":{},\"dropped\":{},\"grains\":{},\"perched\":{},\"split\":{},\"snow\":\"{snow}\",\"view\":\"{view}\"}}",
            stage.name(),
            self.record_sky(),
            left,
            top,
            count(Look::Block),
            count(Look::Ball),
            world.lights.bulbs.len(),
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

    /// A press begins: by a pointer at `clip` in the grid's clip units, or by the keyboard.
    fn press(&mut self, by: Option<u32>, clip: Option<[f32; 2]>) {
        self.presses.push(Press {
            by,
            clip,
            held: true,
            n: self.pressed,
            sent: 0,
            began: None,
        });
        self.pressed += 1;
        self.changed = true;
    }

    /// The presses by `by` let go; all of them for None from a blur.
    fn release(&mut self, by: Option<Option<u32>>) {
        for p in &mut self.presses {
            if by.is_none_or(|by| p.by == by) {
                p.held = false;
            }
        }
    }

    fn uniforms(&self, world: &World, t: f32, srgb: bool, frame: &Frame) -> Vec<u8> {
        let camera = self
            .placed
            .apply(Camera::at(world.framing, world.columns, world.rows, t));
        let mut out: Vec<f32> = camera.matrix.concat();
        out.extend([t, INSET, RADIUS, if srgb { 1.0 } else { 0.0 }]);
        out.extend(draw::sky(self.sky, frame));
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

/// A press that lets snow fall where it is: a pointer's or a key's, from its down to its up.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// The pointer holding it, or None for Enter or Space.
    by: Option<u32>,
    /// Where it is, in the grid's clip units; None from the keyboard, over the top of the tree.
    clip: Option<[f32; 2]>,
    held: bool,
    /// Which press it is, how many flakes it has let go, and when on the frame clock and the
    /// snow's it began: at its first frame.
    n: u64,
    sent: usize,
    began: Option<(f64, f32)>,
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
        for column in &mut camera.matrix {
            for a in 0..2 {
                column[a] *= self.scale[a];
            }
        }
        for a in 0..2 {
            camera.matrix[3][a] += self.centre[a];
            camera.per_cell[a] *= self.scale[a];
        }
        camera
    }

    /// The point in the grid's clip units that the canvas shows at `clip`.
    fn to_grid(self, clip: [f32; 2]) -> [f32; 2] {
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

    /// Once the tree stands, a pointer pressed on it, or Enter or Space, lets snow fall from the next
    /// frame for as long as it is held, following the pointer; during the intro a press does nothing
    /// and asks for no frame.
    fn input(&mut self, event: &InputEvent) {
        let ready = self.stage == Stage::Tree && self.snow.is_some();
        self.changed = false;
        match event {
            InputEvent::Pointer {
                id, phase, x, y, ..
            } if self.canvas[0] > 0.0 => {
                let clip = self.placed.to_grid([
                    2.0 * x / self.canvas[0] - 1.0,
                    1.0 - 2.0 * y / self.canvas[1],
                ]);
                match phase {
                    PointerPhase::Down if ready => self.press(Some(*id), Some(clip)),
                    PointerPhase::Move => {
                        let held = self
                            .presses
                            .iter_mut()
                            .find(|p| p.held && p.by == Some(*id));
                        if let Some(p) = held {
                            p.clip = Some(clip);
                            self.changed = true;
                        }
                    }
                    PointerPhase::Up | PointerPhase::Cancel => self.release(Some(Some(*id))),
                    PointerPhase::Down => {}
                }
            }
            InputEvent::Key {
                code,
                down,
                repeat: false,
                ..
            } if matches!(code.as_str(), "Enter" | "NumpadEnter" | "Space") => {
                if !down {
                    self.release(Some(None));
                } else if ready {
                    self.press(None, None);
                }
            }
            InputEvent::Blur { .. } => self.release(None),
            _ => {}
        }
    }

    fn input_changed(&self) -> bool {
        self.changed
    }

    fn published(&mut self) -> Option<String> {
        self.published.take()
    }

    fn bind(&mut self, inputs: &[Value], at_ms: Option<f64>) -> Result<(), SurfaceError> {
        let [scene, flat, grid @ .., under_bar] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene, whether to view it flat, where the grid lies and where the bar ends, not {} inputs",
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
        // The sky is laid where the bar ends when the tree comes; it is gone once the tree stands.
        self.under_bar = exact_gpu::json::number(under_bar, "under the bar")?;
        let opening = self.text.is_empty();
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.text {
            self.set_scene(scene, at_ms)?;
        } else if self.under_bar != self.sky_under {
            self.relay()?;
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
        let dots = frame.scale.max(1.0);
        let pixels = Pixels {
            wide: frame.width * dots * self.grid[2],
            centre: [
                frame.width * dots * self.grid[0],
                frame.height * dots * self.grid[1],
            ],
        };
        if self.pixels != Some(pixels) {
            self.pixels = Some(pixels);
            if self.laid_on != self.pixels {
                // A scene that cannot be read was refused at bind; this one was read there.
                let _ = self.relay();
            }
        }
        self.placed = self.world.as_ref().map_or(Placement::WHOLE, |w| {
            Placement::new(self.grid, self.canvas, w.columns, w.rows)
        });
        let settled = self.snow_to(frame.now_ms, snowing);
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
            posed = world.pose(t, s, view);
            if let Some(snow) = self.snow.as_ref().filter(|_| snowing >= 0.0) {
                let between = if self.reduce {
                    1.0
                } else {
                    (snowing / TICK).fract()
                };
                world.pose_snow(snow, between, t, &mut posed);
            }
            self.uniforms(world, t, format.is_srgb(), frame)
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
            [&posed.blocks, &posed.balls, &posed.stars, &posed.lights],
        );

        let moving = self.world.as_ref().is_some_and(|w| w.moving(s));
        moving || !settled || turning || !self.presses.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snow;

    #[test]
    fn asked_for_the_flat_view_the_camera_turns_there_and_back_and_the_world_goes_on() {
        let text = "sky 000000 000000\nground 445566\nearth 332211\nsnow ffffff\nblank 333333\naxis 2\npaint l leaf 00ff00\nrow .l.\nrow lll\n";
        let bind = |scene: &mut TreeScene, flat: bool, at: f64| {
            scene
                .bind(
                    &[
                        Value::str(text),
                        Value::Bool(flat),
                        Value::Number(0.5),
                        Value::Number(0.5),
                        Value::Number(1.0),
                        Value::Number(UNDER_BAR),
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
    fn the_sky_follows_the_bar_until_the_calendar_lifts_then_stays() {
        let text = include_str!("../fixtures/sparse.scene");
        let bind = |scene: &mut TreeScene, under: f64| {
            scene
                .bind(
                    &[
                        Value::str(text),
                        Value::Bool(false),
                        Value::Number(0.5),
                        Value::Number(0.5),
                        Value::Number(1.0),
                        Value::Number(under),
                    ],
                    Some(0.0),
                )
                .unwrap()
        };
        let first = |scene: &TreeScene| scene.world.as_ref().unwrap().snow[0].start;
        let mut scene = TreeScene::new();
        bind(&mut scene, 0.67);
        let early = first(&scene);
        assert!(scene.record_sky() == 670.0);
        bind(&mut scene, 0.9);
        assert!(
            scene.record_sky() == 900.0,
            "laid again under the bar as measured now"
        );
        assert!(
            first(&scene)[1] > early[1],
            "the bar ends higher above the grid, and the flakes wait in the higher sky"
        );
        let late = first(&scene);
        scene.stage = Stage::Gathering;
        bind(&mut scene, 0.5);
        assert!(
            scene.record_sky() == 900.0,
            "once it lifts the sky stays where it was"
        );
        assert_eq!(first(&scene), late);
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
            let back = placed.to_grid(camera.project(corner));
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

    /// The app measures where its bar ends; the sky's far edge lies right there on the screen, as
    /// on a phone 390 px by 844 whose bar ends 70 px down, above a grid centred 457 px down.
    #[test]
    fn the_sky_lies_right_under_the_bar_where_the_app_measured_it() {
        let (size, bar, centre) = ([390.0, 844.0], 70.0, 457.0);
        let grid = [0.5, centre / size[1], 1.0];
        let mut scene = TreeScene::new();
        scene
            .bind(
                &[
                    Value::str(include_str!("../fixtures/half.scene")),
                    Value::Bool(false),
                    Value::Number(grid[0] as f64),
                    Value::Number(grid[1] as f64),
                    Value::Number(grid[2] as f64),
                    Value::Number(((centre - bar) / size[0]) as f64),
                ],
                Some(0.0),
            )
            .unwrap();
        let world = scene.world.as_ref().unwrap();
        let camera = Placement::new(grid, size, world.columns, world.rows).apply(world.camera(0.0));
        let highest = world
            .snow
            .iter()
            .map(|f| (1.0 - camera.project(f.start)[1]) * size[1] / 2.0)
            .fold(f32::MAX, f32::min);
        let square = world.square * camera.per_cell[1] * size[1] / 2.0;
        assert!(
            highest >= bar && highest < bar + square,
            "the highest flake starts {highest} px down, under the bar at {bar}"
        );
    }

    #[test]
    fn under_reduce_motion_every_bulb_is_on_from_the_first_frame_and_the_record_counts_them() {
        let mut scene = TreeScene::new();
        scene.reduced_motion(true);
        scene
            .bind(
                &[
                    Value::str(include_str!("../fixtures/half.scene")),
                    Value::Bool(false),
                    Value::Number(0.5),
                    Value::Number(0.5),
                    Value::Number(1.0),
                    Value::Number(UNDER_BAR),
                ],
                Some(0.0),
            )
            .unwrap();
        let s = scene.seconds(0.0);
        let world = scene.world.take().unwrap();
        let bulbs = world.lights.bulbs.len();
        assert!(bulbs > 0);
        assert_eq!(world.pose(0.0, s, 0.0).lights.len(), bulbs);
        assert!(!world.moving(s), "nothing of the intro moves");
        scene.publish(&world, Stage::Tree, "settled", "3d");
        let record = scene.published().unwrap();
        assert!(record.contains(&format!("\"lights\":{bulbs},")), "{record}");
    }

    const TREE: &str =
        "sky 000000 000000\nground 445566\nearth 332211\nsnow ffffff\nblank 333333\naxis 2\npaint l leaf 00ff00\npaint t trunk 884400\n\
                        row .....\nrow .....\nrow ..l..\nrow .lll.\nrow lllll\nrow ..t..\n";

    #[test]
    fn a_tap_after_the_snow_has_rested_a_while_drops_its_flakes_where_it_came() {
        let mut scene = TreeScene::new();
        scene.set_scene(TREE.to_string(), None).unwrap();
        assert!(scene.snow_to(0.0, 30.0), "the year's snow is down");
        let rested = scene.snow.as_ref().unwrap().seconds();
        // Nothing draws while it rests; then a tap comes in the open sky ten seconds on.
        scene.press(Some(1), Some([-0.8, 0.6]));
        scene.release(Some(Some(1)));
        assert!(!scene.snow_to(10_000.0, 40.0), "it falls again");
        assert!(
            scene.presses.is_empty(),
            "a tap is over once its flakes are out"
        );
        let snow = scene.snow.as_ref().unwrap();
        assert!(snow.seconds() >= 40.0 - TICK && rested < 31.0);
        let tapped = scene
            .world
            .as_ref()
            .unwrap()
            .dropped(snow, Some([-0.8, 0.6]), 0.0, 0, 40.0);
        let first: Vec<_> = snow.falling(1.0).collect();
        assert!(!first.is_empty(), "the first of them is in the air");
        let top = |at: [f32; 3], f: &snow::Flake| (at[1] - f.at[1]).abs() < 1.5;
        assert!(
            first.iter().all(|p| tapped.iter().any(|f| top(p.at, f))),
            "where the tap was, not fallen ten seconds"
        );
    }

    fn pointer(phase: PointerPhase, x: f32) -> InputEvent {
        InputEvent::Pointer {
            id: 7,
            phase,
            x,
            y: 20.0,
            dx: 0.0,
            dy: 0.0,
            kind: exact_gpu::PointerKind::Mouse,
            buttons: 1,
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
            meta_key: false,
            at_ms: 0.0,
        }
    }

    #[test]
    fn a_press_held_keeps_snow_falling_where_the_pointer_is_until_it_lets_go() {
        let mut scene = TreeScene::new();
        scene.set_scene(TREE.to_string(), None).unwrap();
        scene.snow_to(0.0, 30.0);
        let dropped = |s: &TreeScene| {
            s.snow.as_ref().unwrap().flake_count() - s.world.as_ref().unwrap().snow.len()
        };
        scene.canvas = [100.0, 100.0];
        scene.input(&pointer(PointerPhase::Down, 10.0));
        assert!(
            !scene.input_changed() && dropped(&scene) == 0,
            "not before the tree stands"
        );
        scene.stage = Stage::Tree;
        scene.input(&pointer(PointerPhase::Down, 10.0));
        assert!(scene.input_changed());
        let frame = |scene: &mut TreeScene, ms: f64| scene.snow_to(ms, 30.0 + ms as f32 / 1000.0);
        frame(&mut scene, 1000.0);
        assert_eq!(dropped(&scene), DROPS, "a tap's worth at once");
        // Held, one more every DROP_EVERY; dragged across the canvas, they follow.
        frame(&mut scene, 1500.0);
        assert_eq!(dropped(&scene), 7);
        scene.input(&pointer(PointerPhase::Move, 90.0));
        frame(&mut scene, 1600.0);
        assert_eq!(dropped(&scene), 8);
        let x: Vec<f32> = scene
            .snow
            .as_ref()
            .unwrap()
            .in_air()
            .map(|at| at[0])
            .collect();
        assert!(
            x[0] < -1.0 && x[x.len() - 1] > 1.0,
            "from the left, then the right: {x:?}"
        );
        scene.input(&pointer(PointerPhase::Up, 90.0));
        frame(&mut scene, 1700.0);
        assert!(scene.presses.is_empty());
        frame(&mut scene, 3000.0);
        assert_eq!(dropped(&scene), 8, "none once it lets go");

        // Held on and on, it snows on: the snow keeps no more grains than it can, as the deep
        // snow bakes, so it is never full.
        scene.input(&pointer(PointerPhase::Down, 50.0));
        for ms in (4000..=24_000).step_by(100) {
            frame(&mut scene, ms as f64);
        }
        assert_eq!(dropped(&scene), 8 + 251);
        assert_eq!(scene.presses.len(), 1, "still held");
        scene.input(&pointer(PointerPhase::Up, 50.0));
        assert!(scene.snow_to(24_100.0, 400.0), "and the snow settles");
    }

    #[test]
    fn enter_held_keeps_snow_falling_over_the_top_of_the_tree() {
        let mut scene = TreeScene::new();
        scene.set_scene(TREE.to_string(), None).unwrap();
        scene.snow_to(0.0, 30.0);
        scene.stage = Stage::Tree;
        let key = |down, repeat| InputEvent::Key {
            code: "Enter".into(),
            key: "Enter".into(),
            down,
            repeat,
            at_ms: 0.0,
        };
        scene.input(&key(true, false));
        scene.input(&key(true, true));
        scene.snow_to(1000.0, 31.0);
        scene.snow_to(2000.0, 32.0);
        let count = |s: &TreeScene| s.snow.as_ref().unwrap().flake_count();
        assert_eq!(count(&scene), 13, "a repeat is the same press");
        scene.input(&key(false, false));
        scene.snow_to(3000.0, 33.0);
        assert_eq!(count(&scene), 13);
    }
}
