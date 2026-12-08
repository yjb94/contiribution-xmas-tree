//! The home's GPU surface: the field of letter trees (`home.rs`) under snow that never stops.
//! Its inputs are the scene, whether to show the title flat, and whether the home is on top. Asked
//! for the flat view, the letters tip back into the flat title as the camera turns to look straight
//! down, and stand up again; the snow on them falls off as they tip. While the home is covered the
//! surface draws nothing and its snow waits. It takes no taps.

use exact_gpu::{wgpu, Frame, Surface, SurfaceError, Value};

use crate::draw::{self, Gpu};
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
    /// Whether the app asks for the flat title, and the turn toward it: where the title stood at
    /// the last frame (0 standing, 1 flat), where the turn began and when, on the frame clock.
    flat: bool,
    progress: f32,
    turn_from: f32,
    turn_at: Option<f64>,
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
            flat: false,
            progress: 0.0,
            turn_from: 0.0,
            turn_at: None,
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
        let snow = home.snowfall(self.flat, self.seed);
        // The snow's clock goes on from where the flakes already down came to rest.
        self.snowing = snow.seconds();
        self.next = self.snowing;
        self.snow = Some(snow);
        self.standing = vec![!self.flat; home.letters.len()];
        self.home = Some(home);
        self.flakes = 0;
        self.text = text;
        Ok(())
    }

    /// The title's turn at `now`, moving at a steady pace from where the last change found it; at
    /// once for a person who would rather not watch it.
    fn progress_at(&mut self, now: f64) -> f32 {
        let to = if self.flat { 1.0 } else { 0.0 };
        let at = *self.turn_at.get_or_insert(now);
        let gone = if self.reduce {
            1.0
        } else {
            ((now - at) / 1000.0) as f32 / TURN
        };
        self.progress = if to > self.turn_from {
            (self.turn_from + gone).min(to)
        } else {
            (self.turn_from - gone).max(to)
        };
        self.progress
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

    fn bind(&mut self, inputs: &[Value], at_ms: Option<f64>) -> Result<(), SurfaceError> {
        let [scene, flat, shown] = inputs else {
            return Err(SurfaceError(format!(
                "expected the scene, whether to lay it flat and whether it shows, not {} inputs",
                inputs.len()
            )));
        };
        let (&Value::Bool(flat), &Value::Bool(shown)) = (flat, shown) else {
            return Err(SurfaceError("flat and shown: expected bools".into()));
        };
        let opening = self.text.is_empty();
        if flat != self.flat || opening {
            self.flat = flat;
            self.turn_from = if opening {
                if flat {
                    1.0
                } else {
                    0.0
                }
            } else {
                self.progress
            };
            self.turn_at = at_ms;
        }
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
        let progress = self.progress_at(frame.now_ms);
        let turning = progress != if self.flat { 1.0 } else { 0.0 };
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
            let sky = home.sky.map(|v| v as f32 / 255.0);
            let srgb = if format.is_srgb() { 1.0 } else { 0.0 };
            let mut out: Vec<f32> = eye.matrix.concat();
            out.extend([camera, INSET, RADIUS, srgb]);
            out.extend([sky[0], sky[1], sky[2], 1.0]);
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
            [&blocks, &[], &[]],
        );
        self.shown && (turning || !self.reduce)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "sky 000000\nground 111111\nsnow ffffff\ntrunk 884400\n\
        letter 0 4\nleaf 0 2 00ff00 00aa00\nleaf 0 3 00ff00 00aa00\nleaf 0 4 00ff00 00aa00\n";

    fn bind(scene: &mut HomeScene, flat: bool, shown: bool, at: f64) {
        scene
            .bind(
                &[Value::str(TEXT), Value::Bool(flat), Value::Bool(shown)],
                Some(at),
            )
            .unwrap();
    }

    #[test]
    fn the_title_opens_flat_rises_at_a_steady_pace_and_lies_down_again() {
        let mut scene = HomeScene::new();
        bind(&mut scene, true, true, 0.0);
        assert_eq!(scene.progress_at(0.0), 1.0, "it opens flat without a turn");
        assert!(
            scene.standing.iter().all(|s| !s),
            "the flat letters are not in the snow's way"
        );
        bind(&mut scene, false, true, 1000.0);
        let half = scene.progress_at(1000.0 + 500.0 * TURN as f64);
        assert!((half - 0.5).abs() < 1e-3, "{half}");
        assert_eq!(scene.progress_at(1000.0 + 1000.0 * TURN as f64), 0.0);
        bind(&mut scene, true, true, 5000.0);
        assert_eq!(scene.progress_at(5000.0 + 1000.0 * TURN as f64), 1.0);
        let mut still = HomeScene::new();
        still.reduced_motion(true);
        bind(&mut still, true, true, 0.0);
        bind(&mut still, false, true, 100.0);
        assert_eq!(still.progress_at(100.0), 0.0, "no turn under Reduce Motion");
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
