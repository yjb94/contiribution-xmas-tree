//! The contribution tree's GPU surface: the world (`world.rs`) seen through the camera
//! (`view.rs`). It opens on the intro (`intro.rs`): the calendar lays itself down while the app
//! waits for GitHub, its days pop once the answer comes, and the camera turns from the flat calendar
//! to the 3D view as the calendar rises into the sky, where it stays while the snow (`snow.rs`)
//! falls from the sky and settles. Once the star is in, the string of lights round the tree
//! (`lights.rs`) comes on bulb by bulb; when the lights and the snow are still it draws no more
//! frames. Once the tree stands, a finger (`gesture.rs`) dragged up or down the canvas tilts the
//! view between 3D and flat as far as it goes, the world and its snow going on as they were; a tap
//! drops snow where it comes, and a finger held still lets snow fall where it is until it lifts,
//! as Enter or Space does from over the tree.

use exact_gpu::{wgpu, Frame, InputEvent, PointerPhase, Surface, SurfaceError, Value};

use crate::draw::{self, Gpu};
use crate::gesture::{End, Finger, Snow, Tilt, TRAVEL};
use crate::home::{INSET, RADIUS};
use crate::intro::{Pixels, Stage};
use crate::scene::{Rgb, Scene};
use crate::snow::{Snowfall, GRAINS_PER_FLAKE, TICK};
use crate::view::Camera;
use crate::world::{Look, Posed, World, DROPS, DROP_EVERY};

/// The tree has no fog: it starts past anything the orthographic view puts in depth.
const NO_FOG: [f32; 4] = [1e9, 2e9, 0.0, 0.0];
/// Seconds a whole turn between the 3D view and the flat one takes once the finger lets go.
const TURN: f32 = 0.8;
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
    /// How flat the view is, which only a finger moves, and where it stood at the last frame (0
    /// the 3D view, 1 flat); the finger on the canvas, if one is down.
    tilt: Tilt,
    view: f32,
    finger: Option<Finger>,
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
            tilt: Tilt::resting(End::Deep, TURN),
            view: 0.0,
            finger: None,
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
        if self.finger.take().is_some() {
            self.tilt.release(0.0, at_ms, self.reduce);
        }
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

    /// The view at `now`; a finger held still long enough lets snow fall from then.
    fn step(&mut self, now: f64) -> f32 {
        if let Some(finger) = self.finger.as_mut() {
            let (id, heard) = (finger.id, finger.wait(now));
            self.snow_for(id, heard);
        }
        self.view = self.tilt.at(now);
        self.view
    }

    /// Whether nothing the person did still moves the scene: no finger deciding what it is, no view
    /// settling, no press letting snow fall.
    fn idle(&self) -> bool {
        !self.finger.as_ref().is_some_and(Finger::deciding)
            && !self.tilt.moving()
            && self.presses.is_empty()
    }

    /// Brings the snow to `snowing` seconds on its clock, `now` on the frame clock, and lets the
    /// presses drop theirs there; whether it has stopped. No frame comes while the snow rests, so
    /// its clock is caught up first: a press's flakes start when it came, not when the snow last
    /// moved. A press lets its first `DROPS` go from when it began, `DROP_EVERY` apart, and one
    /// more as often while it is held, where it is held then; those a late frame finds due go at
    /// once. Once the snow is full, a held press lets no more go and is over.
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
                let began = *press.began.get_or_insert(now);
                let from = *press
                    .from
                    .get_or_insert(snow.seconds() - ((now - began) / 1000.0) as f32);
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

    /// A press begins: by a pointer at `clip` in the grid's clip units, or by the keyboard; at
    /// `began` on the frame clock, or at the next frame.
    fn press(&mut self, by: Option<u32>, clip: Option<[f32; 2]>, began: Option<f64>) {
        self.presses.push(Press {
            by,
            clip,
            held: true,
            n: self.pressed,
            sent: 0,
            began,
            from: None,
        });
        self.pressed += 1;
    }

    /// The presses by `by` let go; all of them for None from a blur.
    fn release(&mut self, by: Option<Option<u32>>) {
        for p in &mut self.presses {
            if by.is_none_or(|by| p.by == by) {
                p.held = false;
            }
        }
    }

    /// The point in the grid's clip units that the canvas shows at `[x, y]` points.
    fn clip(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        self.placed.to_grid([
            2.0 * x / self.canvas[0] - 1.0,
            1.0 - 2.0 * y / self.canvas[1],
        ])
    }

    /// Lets snow fall as the finger `id` asks.
    fn snow_for(&mut self, id: u32, heard: Snow) {
        match heard {
            Snow::Nothing => {}
            Snow::Tap(at) => {
                self.press(Some(id), Some(self.clip(at)), None);
                self.release(Some(Some(id)));
            }
            Snow::Hold(at, began) => self.press(Some(id), Some(self.clip(at)), Some(began)),
            Snow::Follow(at) => {
                let clip = self.clip(at);
                let held = self.presses.iter_mut().find(|p| p.held && p.by == Some(id));
                if let Some(p) = held {
                    p.clip = Some(clip);
                }
            }
            Snow::LetGo => self.release(Some(Some(id))),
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
    /// snow's it began: a long press when it began, though no frame came then, and the rest at
    /// their first frame.
    n: u64,
    sent: usize,
    began: Option<f64>,
    from: Option<f32>,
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

    /// Once the tree stands, a finger on it tilts the view, taps or lets snow fall as `Finger` tells,
    /// and Enter or Space lets snow fall over the tree for as long as it is held. During the intro
    /// neither does anything or asks for a frame. One finger at a time: another is not heard.
    fn input(&mut self, event: &InputEvent) {
        let ready = self.stage == Stage::Tree && self.snow.is_some();
        self.changed = false;
        match event {
            InputEvent::Pointer {
                id,
                phase,
                x,
                y,
                at_ms,
                ..
            } if self.canvas[1] > 0.0 => {
                let (at, travel) = ([*x, *y], TRAVEL * self.canvas[1]);
                let heard = match (phase, &mut self.finger) {
                    // A finger down again before its lift came (the lift went astray) starts over.
                    (PointerPhase::Down, stale)
                        if ready && stale.as_ref().is_none_or(|f| f.id == *id) =>
                    {
                        let gone = stale.take().map_or(Snow::Nothing, |mut f| {
                            f.cancel(*at_ms, &mut self.tilt, self.reduce)
                        });
                        self.snow_for(*id, gone);
                        self.finger = Some(Finger::down(*id, at, *at_ms));
                        Snow::Nothing
                    }
                    (PointerPhase::Move, Some(f)) if f.id == *id => {
                        f.moved(at, *at_ms, &mut self.tilt, travel)
                    }
                    (PointerPhase::Up, Some(f)) if f.id == *id => {
                        let heard = f.lift(at, *at_ms, &mut self.tilt, travel, self.reduce);
                        self.finger = None;
                        heard
                    }
                    (PointerPhase::Cancel, Some(f)) if f.id == *id => {
                        let heard = f.cancel(*at_ms, &mut self.tilt, self.reduce);
                        self.finger = None;
                        heard
                    }
                    _ => return,
                };
                self.changed = true;
                self.snow_for(*id, heard);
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
                    self.press(None, None, None);
                    self.changed = true;
                }
            }
            InputEvent::Blur { at_ms } => {
                // The view a finger held part way carries on to the nearer end.
                if let Some(mut finger) = self.finger.take() {
                    finger.cancel(*at_ms, &mut self.tilt, self.reduce);
                    self.changed = true;
                }
                self.release(None);
            }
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
        let [scene, grid @ .., under_bar] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene, where the grid lies and where the bar ends, not {} inputs",
                inputs.len()
            )));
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
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.text {
            self.set_scene(scene, at_ms)?;
        } else if self.under_bar != self.sky_under {
            self.relay()?;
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
        let view = self.step(frame.now_ms);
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
        moving || !settled || !self.idle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snow;

    #[test]
    fn the_sky_follows_the_bar_until_the_calendar_lifts_then_stays() {
        let text = include_str!("../fixtures/sparse.scene");
        let bind = |scene: &mut TreeScene, under: f64| {
            scene
                .bind(
                    &[
                        Value::str(text),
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
        scene.press(Some(1), Some([-0.8, 0.6]), None);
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

    fn pointer(phase: PointerPhase, [x, y]: [f32; 2], at_ms: f64) -> InputEvent {
        InputEvent::Pointer {
            id: 7,
            phase,
            x,
            y,
            dx: 0.0,
            dy: 0.0,
            kind: exact_gpu::PointerKind::Touch,
            buttons: 1,
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
            meta_key: false,
            at_ms,
        }
    }

    /// The small tree standing with its year's snow down, on a canvas 400 points by 800: a whole
    /// turn is 320 points of travel.
    fn standing() -> TreeScene {
        let mut scene = TreeScene::new();
        scene.set_scene(TREE.to_string(), None).unwrap();
        scene.snow_to(0.0, 30.0);
        scene.canvas = [400.0, 800.0];
        scene.stage = Stage::Tree;
        scene
    }

    const TRAVELS: f32 = 320.0;

    /// A frame `ms` on the frame clock, the snow 30 s on at 0: the view it shows.
    fn frame(scene: &mut TreeScene, ms: f64) -> f32 {
        let view = scene.step(ms);
        scene.snow_to(ms, 30.0 + ms as f32 / 1000.0);
        view
    }

    fn dropped(scene: &TreeScene) -> usize {
        scene.snow.as_ref().unwrap().flake_count() - scene.world.as_ref().unwrap().snow.len()
    }

    #[test]
    fn a_drag_tilts_the_view_as_far_as_it_goes_holds_it_there_and_lets_no_snow_fall() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        scene.input(&pointer(Down, [200.0, 300.0], 1000.0));
        frame(&mut scene, 1016.0);
        // Past the slop it is a drag, and the view follows it from there, down toward flat.
        scene.input(&pointer(Move, [200.0, 320.0], 1050.0));
        scene.input(&pointer(Move, [205.0, 300.0 + TRAVELS / 4.0], 1100.0));
        assert!((frame(&mut scene, 1116.0) - 0.25).abs() < 1e-4);
        for ms in [1500.0, 2000.0, 3000.0] {
            assert!(
                (frame(&mut scene, ms) - 0.25).abs() < 1e-4,
                "held part way, long past the long press"
            );
        }
        assert!(scene.idle(), "a finger held still asks for no frames");
        scene.input(&pointer(Up, [205.0, 300.0 + TRAVELS / 4.0], 3100.0));
        assert!(!scene.idle());
        let settling = frame(&mut scene, 3200.0);
        assert!(settling > 0.0 && settling < 0.25, "{settling}");
        assert_eq!(frame(&mut scene, 4000.0), 0.0, "on to the nearer end");
        assert!(scene.idle(), "and the scene rests");
        assert_eq!(dropped(&scene), 0, "a drag lets no snow fall");
    }

    #[test]
    fn letting_go_past_half_way_lays_it_flat_and_a_flick_up_stands_it_up_again() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        let low = 120.0 + 0.6 * TRAVELS;
        scene.input(&pointer(Down, [200.0, 100.0], 0.0));
        scene.input(&pointer(Move, [200.0, 120.0], 30.0));
        scene.input(&pointer(Move, [200.0, low], 400.0));
        scene.input(&pointer(Up, [200.0, low], 600.0));
        assert_eq!(frame(&mut scene, 2000.0), 1.0, "flat");
        // A fifth of the way up in 60 ms: back to 3D, though flat is nearer.
        let top = 385.0 - 0.2 * TRAVELS;
        scene.input(&pointer(Down, [200.0, 400.0], 3000.0));
        scene.input(&pointer(Move, [200.0, 385.0], 3020.0));
        scene.input(&pointer(Move, [200.0, top], 3080.0));
        scene.input(&pointer(Up, [200.0, top], 3080.0));
        let soon = frame(&mut scene, 3100.0);
        assert!(soon < 0.8, "{soon}");
        assert_eq!(frame(&mut scene, 5000.0), 0.0);
        assert_eq!(dropped(&scene), 0);
    }

    #[test]
    fn a_tap_drops_a_taps_worth_where_it_came_and_moves_no_view() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        scene.input(&pointer(Down, [40.0, 160.0], 1000.0));
        scene.input(&pointer(Move, [44.0, 165.0], 1040.0));
        frame(&mut scene, 1050.0);
        assert_eq!(dropped(&scene), 0, "not until it lifts");
        scene.input(&pointer(Up, [44.0, 165.0], 1100.0));
        assert_eq!(frame(&mut scene, 1116.0), 0.0);
        assert_eq!(dropped(&scene), DROPS);
        let snow = scene.snow.as_ref().unwrap();
        assert!(
            snow.in_air().all(|at| at[0] < -1.0),
            "on the left, where it came"
        );
        frame(&mut scene, 3000.0);
        assert_eq!(dropped(&scene), DROPS, "and no more");
        assert!(scene.presses.is_empty());
    }

    #[test]
    fn a_long_press_lets_snow_fall_until_it_lifts_and_dragged_on_it_sweeps_the_snow_not_the_view() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        scene.stage = Stage::Calendar;
        scene.input(&pointer(Down, [40.0, 160.0], 0.0));
        assert!(!scene.input_changed(), "not before the tree stands");
        scene.stage = Stage::Tree;
        scene.input(&pointer(Down, [40.0, 160.0], 1000.0));
        assert!(scene.input_changed());
        frame(&mut scene, 1200.0);
        assert_eq!(dropped(&scene), 0, "not before the long press");
        frame(&mut scene, 1300.0);
        assert_eq!(dropped(&scene), DROPS, "a tap's worth as it begins");
        // Held, one more every DROP_EVERY; dragged across the canvas, they follow.
        frame(&mut scene, 1800.0);
        assert_eq!(dropped(&scene), 7);
        scene.input(&pointer(Move, [360.0, 160.0], 1850.0));
        assert_eq!(frame(&mut scene, 1900.0), 0.0, "the view stays");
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
        scene.input(&pointer(Up, [360.0, 160.0], 2000.0));
        frame(&mut scene, 2000.0);
        assert!(scene.presses.is_empty());
        frame(&mut scene, 3300.0);
        assert_eq!(dropped(&scene), 8, "none once it lets go");

        // Held on and on, it snows on: the snow keeps no more grains than it can, as the deep
        // snow bakes, so it is never full.
        scene.input(&pointer(Down, [200.0, 400.0], 4000.0));
        for ms in (4000..=24_000).step_by(100) {
            frame(&mut scene, ms as f64);
        }
        assert_eq!(dropped(&scene), 8 + 247);
        assert_eq!(scene.presses.len(), 1, "still held");
        scene.input(&pointer(Up, [200.0, 400.0], 24_000.0));
        assert!(scene.snow_to(24_100.0, 400.0), "and the snow settles");
        assert_eq!(scene.step(30_000.0), 0.0);
        assert!(scene.idle());
    }

    #[test]
    fn a_long_press_no_frame_saw_begin_has_let_as_much_snow_fall_by_the_next_as_if_frames_had_come()
    {
        use PointerPhase::{Down, Up};
        let mut scene = standing();
        scene.input(&pointer(Down, [200.0, 400.0], 1000.0));
        // The first frame comes a second on: the long press began at 1.3 s, 0.7 s ago.
        frame(&mut scene, 2000.0);
        assert_eq!(dropped(&scene), 1 + 700 / 80);
        scene.input(&pointer(Up, [200.0, 400.0], 2000.0));
        frame(&mut scene, 2016.0);
        assert_eq!(dropped(&scene), 1 + 700 / 80);
    }

    #[test]
    fn a_view_held_part_way_never_stays_there_when_focus_leaves_or_the_lift_goes_astray() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        scene.input(&pointer(Down, [200.0, 300.0], 0.0));
        scene.input(&pointer(Move, [200.0, 300.0 + 0.3 * TRAVELS], 200.0));
        scene.input(&InputEvent::Blur { at_ms: 1000.0 });
        assert!(scene.input_changed(), "a frame comes to carry it on");
        assert_eq!(frame(&mut scene, 3000.0), 0.0);
        assert!(scene.idle());

        // Past half way, its lift lost, the same pointer comes down again: the view carries on
        // flat, and the new finger is heard.
        scene.input(&pointer(Down, [200.0, 100.0], 4000.0));
        scene.input(&pointer(Move, [200.0, 100.0 + 0.7 * TRAVELS], 4200.0));
        scene.input(&pointer(Down, [100.0, 300.0], 5000.0));
        assert!(scene.input_changed());
        scene.input(&pointer(Up, [100.0, 300.0], 5100.0));
        assert_eq!(frame(&mut scene, 7000.0), 1.0);
        assert_eq!(dropped(&scene), DROPS, "a tap");
    }

    #[test]
    fn during_the_intro_a_finger_neither_tilts_the_view_nor_lets_snow_fall() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = TreeScene::new();
        scene.set_scene(TREE.to_string(), None).unwrap();
        scene.canvas = [400.0, 800.0];
        for stage in [Stage::Calendar, Stage::Highlight, Stage::Gathering] {
            scene.stage = stage;
            scene.input(&pointer(Down, [200.0, 100.0], 0.0));
            scene.input(&pointer(Move, [200.0, 500.0], 300.0));
            scene.input(&pointer(Up, [200.0, 500.0], 400.0));
            assert!(!scene.input_changed(), "{stage:?}");
            assert_eq!(scene.step(1000.0), 0.0);
            assert!(scene.idle() && scene.finger.is_none());
        }
    }

    #[test]
    fn under_reduce_motion_a_drag_still_tilts_the_view_and_letting_go_lands_at_once() {
        use PointerPhase::{Down, Move, Up};
        let mut scene = standing();
        scene.reduced_motion(true);
        scene.input(&pointer(Down, [200.0, 100.0], 0.0));
        scene.input(&pointer(Move, [200.0, 120.0], 30.0));
        scene.input(&pointer(Move, [200.0, 100.0 + 0.6 * TRAVELS], 300.0));
        assert!((scene.step(300.0) - 0.6).abs() < 1e-4);
        scene.input(&pointer(Up, [200.0, 100.0 + 0.6 * TRAVELS], 500.0));
        assert_eq!(scene.step(500.0), 1.0);
        assert!(scene.idle());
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
