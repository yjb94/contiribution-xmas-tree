//! The home's GPU surface: the field of letter trees (`home.rs`) under snow that never stops.
//! Its inputs are the scene, whether it still lies flat as it opens, and whether the home is on
//! top. It opens on the flat title and rises once the app says. A drag on the home (`gesture.rs`),
//! which the app posts as messages, tips the letters back into the flat title as the camera turns
//! to look straight down, as far as the finger goes, and stands them up again; the snow on them
//! falls off as they tip. While the home is covered the surface draws nothing and its snow waits.
//! It takes no taps.

use exact_gpu::{wgpu, Frame, InputEvent, Surface, SurfaceError, Value};

use crate::draw::{self, Gpu};
use crate::gesture::{End, Tilt, TRAVEL};
use crate::home::{Home, CATCH_UP, INSET, MOST_GRAINS, RADIUS, RATE, TURN};
use crate::snow::{Snowfall, TICK};
use crate::view::smoothstep;

/// The grains may run this far over the most the snow keeps before the oldest melt at once.
const MELT_EVERY: usize = 500;

pub struct HomeScene {
    text: String,
    seed: u64,
    home: Option<Home>,
    snow: Option<Snowfall>,
    /// Which letters stand in the snow's way.
    standing: Vec<bool>,
    reduce: bool,
    /// Whether the app still has it lie flat as it opens; how flat the title is, which a finger
    /// moves once it has risen, and where it stood at the last frame (0 standing, 1 flat); the
    /// canvas's height, which a drag's points are a share of.
    lying: bool,
    tilt: Tilt,
    progress: f32,
    height: f32,
    shown: bool,
    /// The snow's clock in seconds, the frame it last moved on, and when the next flake of the
    /// endless snow lets go and how many have.
    snowing: f32,
    last: Option<f64>,
    next: f32,
    flakes: u64,
    record: String,
    published: Option<String>,
    gpu: Option<Gpu>,
}

impl HomeScene {
    pub fn new() -> Self {
        HomeScene {
            text: String::new(),
            seed: 0,
            home: None,
            snow: None,
            standing: Vec::new(),
            reduce: false,
            lying: false,
            tilt: Tilt::resting(End::Deep, TURN),
            progress: 0.0,
            height: 0.0,
            shown: true,
            snowing: 0.0,
            last: None,
            next: 0.0,
            flakes: 0,
            record: String::new(),
            published: None,
            gpu: None,
        }
    }

    fn set_scene(&mut self, text: String) -> Result<(), SurfaceError> {
        let home = Home::parse(&text).map_err(SurfaceError)?;
        self.seed = text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        });
        let flat = self.progress >= 0.5;
        let snow = home.snowfall(flat, self.seed);
        // The snow's clock goes on from where the flakes already down came to rest.
        self.snowing = snow.seconds();
        self.next = self.snowing;
        self.snow = Some(snow);
        self.standing = vec![!flat; home.letters.len()];
        self.home = Some(home);
        self.flakes = 0;
        self.text = text;
        Ok(())
    }

    /// Runs the snow to the frame at `now`: the letters that tipped past half way stand or lie in
    /// its way, the endless snow lets its flakes go, and the oldest grains melt.
    fn snow_to(&mut self, frame: &Frame) {
        let (Some(home), Some(snow)) = (self.home.as_ref(), self.snow.as_mut()) else {
            return;
        };
        for (letter, standing) in home.letters.iter().zip(self.standing.iter_mut()) {
            let up = letter.tipped(self.progress) < 0.5;
            if up != *standing {
                letter.stand(snow, up);
                *standing = up;
            }
        }
        let gone = self
            .last
            .map_or(0.0, |last| ((frame.now_ms - last) / 1000.0) as f32);
        self.last = Some(frame.now_ms);
        self.snowing += if frame.seekable {
            gone
        } else {
            gone.min(CATCH_UP)
        };
        while !self.reduce && self.next <= self.snowing {
            snow.add(home.falling(self.seed, self.flakes, self.next));
            self.flakes += 1;
            self.next += 1.0 / RATE;
        }
        if self.reduce {
            snow.settle();
        } else {
            snow.advance((self.snowing / TICK) as u32);
        }
        if snow.grain_count() > MOST_GRAINS + MELT_EVERY {
            snow.melt(MOST_GRAINS);
        }
    }

    /// The record the app reads as `exactSurface("home_scene")`, kept for when it changes.
    fn publish(&mut self, view: &str) {
        let record = format!(
            "{{\"view\":\"{view}\",\"letters\":{},\"snow\":\"{}\"}}",
            self.home.as_ref().map_or(0, |h| h.letters.len()),
            if self.reduce { "still" } else { "falling" },
        );
        if record != self.record {
            self.published = Some(record.clone());
            self.record = record;
        }
    }
}

impl Surface for HomeScene {
    fn reduced_motion(&mut self, reduce: bool) {
        self.reduce = reduce;
    }

    fn opaque(&self) -> bool {
        true
    }

    fn published(&mut self) -> Option<String> {
        self.published.take()
    }

    /// The app's drag on the home, as it posts it: `drag <dy>` for each move, `release <vy>` as
    /// the finger lets go, in points and points a second down the screen.
    fn input(&mut self, event: &InputEvent) {
        let InputEvent::Message { text, at_ms } = event else {
            return;
        };
        let mut words = text.split(' ');
        let (Some(what), Some(Ok(points))) = (words.next(), words.next().map(str::parse::<f32>))
        else {
            return;
        };
        if self.lying || self.height <= 0.0 {
            return;
        }
        let travel = TRAVEL * self.height;
        match what {
            "drag" => {
                if !self.tilt.held() {
                    self.tilt.grab(*at_ms);
                }
                self.tilt.drag(points / travel);
            }
            "release" => self
                .tilt
                .release(points / travel, Some(*at_ms), self.reduce),
            _ => {}
        }
    }

    fn bind(&mut self, inputs: &[Value], at_ms: Option<f64>) -> Result<(), SurfaceError> {
        let [scene, lying, shown] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene, whether it still lies flat and whether it shows, not {} inputs",
                inputs.len()
            )));
        };
        let (&Value::Bool(lying), &Value::Bool(shown)) = (lying, shown) else {
            return Err(SurfaceError("lying and shown: expected bools".into()));
        };
        let end = if lying { End::Flat } else { End::Deep };
        if self.text.is_empty() {
            self.tilt = Tilt::resting(end, TURN);
            self.progress = if lying { 1.0 } else { 0.0 };
        } else if lying != self.lying {
            self.tilt.settle(end, at_ms, self.reduce);
        }
        self.lying = lying;
        let scene = exact_gpu::json::text(scene, "scene")?;
        if scene != self.text {
            self.set_scene(scene)?;
        }
        if shown && !self.shown {
            self.last = None;
        }
        self.shown = shown;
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
        let progress = self.tilt.at(frame.now_ms);
        self.progress = progress;
        self.height = frame.height;
        let turning = self.tilt.moving();
        let camera = smoothstep(0.0, 1.0, progress);
        let eye = Home::eye(camera, frame.width.max(1.0) / frame.height.max(1.0));
        if self.shown {
            self.snow_to(frame);
        }
        self.publish(match progress {
            0.0 => "3d",
            1.0 => "flat",
            _ => "turning",
        });
        let between = if self.reduce {
            1.0
        } else {
            (self.snowing / TICK).fract()
        };
        let blocks = match (self.home.as_ref(), self.snow.as_ref()) {
            (Some(home), Some(snow)) => home.pose(progress, snow, between),
            _ => Vec::new(),
        };
        let uniforms = self.home.as_ref().map(|home| {
            let srgb = if format.is_srgb() { 1.0 } else { 0.0 };
            let mut out: Vec<f32> = eye.matrix.concat();
            out.extend([camera, INSET, RADIUS, srgb]);
            out.extend(draw::sky(home.sky, frame));
            out.extend([0.0; 4]);
            out.extend([eye.fog[0], eye.fog[1], 0.0, 0.0]);
            out.iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<u8>>()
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
            [&blocks, &[], &[], &[]],
        );
        self.shown && (turning || !self.reduce)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "sky 000000 000000\nground 111111\nsnow ffffff\ntrunk 884400\n\
        letter 0 4\nleaf 0 2 00ff00 00aa00\nleaf 0 3 00ff00 00aa00\nleaf 0 4 00ff00 00aa00\n";

    fn bind(scene: &mut HomeScene, lying: bool, shown: bool, at: f64) {
        scene
            .bind(
                &[Value::str(TEXT), Value::Bool(lying), Value::Bool(shown)],
                Some(at),
            )
            .unwrap()
    }

    /// The app posts a drag on the home of a canvas 800 points high: 320 points a whole turn.
    fn post(scene: &mut HomeScene, text: &str, at_ms: f64) {
        scene.height = 800.0;
        scene.input(&InputEvent::Message {
            text: text.into(),
            at_ms,
        });
    }

    #[test]
    fn the_title_opens_flat_and_rises_once_the_app_says() {
        let mut scene = HomeScene::new();
        bind(&mut scene, true, true, 0.0);
        assert_eq!(scene.tilt.at(0.0), 1.0, "it opens flat without a turn");
        assert!(
            scene.standing.iter().all(|s| !s),
            "the flat letters are not in the snow's way"
        );
        post(&mut scene, "drag -100", 100.0);
        assert_eq!(scene.tilt.at(100.0), 1.0, "no drag before it rises");
        bind(&mut scene, false, true, 1000.0);
        let half = scene.tilt.at(1000.0 + 500.0 * TURN as f64);
        assert!((half - 0.5).abs() < 1e-3, "{half}");
        assert_eq!(scene.tilt.at(1000.0 + 1000.0 * TURN as f64), 0.0);
        let mut still = HomeScene::new();
        still.reduced_motion(true);
        bind(&mut still, true, true, 0.0);
        bind(&mut still, false, true, 100.0);
        assert_eq!(still.tilt.at(100.0), 0.0, "no turn under Reduce Motion");
    }

    #[test]
    fn a_drag_lays_the_title_as_far_as_the_finger_goes_and_letting_go_carries_it_to_an_end() {
        let mut scene = HomeScene::new();
        bind(&mut scene, false, true, 0.0);
        post(&mut scene, "drag 160", 5000.0);
        assert!(
            (scene.tilt.at(5000.0) - 0.5).abs() < 1e-5,
            "half the travel"
        );
        post(&mut scene, "drag 64", 5100.0);
        assert!((scene.tilt.at(9000.0) - 0.7).abs() < 1e-5, "held there");
        post(&mut scene, "release 0", 9000.0);
        assert!(scene.tilt.moving());
        assert_eq!(scene.tilt.at(11_000.0), 1.0, "on to the flat title");
        // A short flick up stands it up again.
        post(&mut scene, "drag -40", 12_000.0);
        post(&mut scene, "release -600", 12_050.0);
        assert_eq!(scene.tilt.at(14_000.0), 0.0);
        assert!(!scene.tilt.moving());

        let mut still = HomeScene::new();
        still.reduced_motion(true);
        bind(&mut still, false, true, 0.0);
        post(&mut still, "drag 200", 100.0);
        assert!(
            (still.tilt.at(100.0) - 0.625).abs() < 1e-5,
            "it still follows the finger"
        );
        post(&mut still, "release 0", 200.0);
        assert_eq!(still.tilt.at(200.0), 1.0, "and lands at once");
    }

    #[test]
    fn snow_falls_through_the_whole_sky_from_the_first_frame() {
        let frame = |now_ms: f64| Frame {
            width: 390.0,
            height: 844.0,
            scale: 1.0,
            now_ms,
            seekable: true,
            period_ms: 0.0,
            children_generation: 0,
            shader_generation: 0,
            headroom: 1.0,
        };
        let mut scene = HomeScene::new();
        bind(&mut scene, true, true, 0.0);
        scene.snow_to(&frame(0.0));
        scene.snow_to(&frame(40.0));
        let snow = scene.snow.as_ref().unwrap();
        let heights: Vec<f32> = snow.falling(1.0).map(|p| p.at[1]).collect();
        assert!(
            heights.len() >= 30 * crate::snow::GRAINS_PER_FLAKE,
            "{} cubes in the air",
            heights.len()
        );
        assert!(
            heights.iter().any(|&y| y < 5.0) && heights.iter().any(|&y| y > 12.0),
            "low and high in the sky"
        );
        let start = snow.seconds();
        scene.snow_to(&frame(540.0));
        let gone = scene.snow.as_ref().unwrap().seconds() - start;
        assert!(
            (gone - 0.5).abs() < 0.05,
            "the snow moves on at once: {gone}"
        );
    }
}
