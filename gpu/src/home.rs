//! The home's world: a night field where the title stands as trees, one for each letter, its
//! leaves the letter's cells on a trunk, the three lines of the title at three depths. Each letter
//! tips back onto the field, the cells of its leaves becoming the flat cells of the title, and
//! stands up again; snow (`snow.rs`) falls on it without end. Read once from the text
//! `homeScene()` in `app.ts` writes, one record per line:
//!
//! ```text
//! sky 25305d              the night, which the far field fades into
//! ground 2b3768           the field
//! snow ebedf0             a snowflake's colour
//! trunk 795548            the trunks' colour
//! letter -10 14           a letter tree this many cells toward the viewer, its row 14 lowest
//! leaf 2 10 9be9a8 40c463 a leaf of the last letter: the title's column and row, its colour
//!                         standing and lying flat
//! ```
//!
//! World units are cells: x to the right, y up, z toward the viewer, from the title's middle.

use std::f32::consts::FRAC_PI_2;

use crate::scene::{number, rgb, Rgb};
use crate::snow::{self, Flake, Snowfall, TICK};
use crate::view::{smoothstep, turn, Vec3};
use crate::world::{between, mix_rgb, noise, Instance, FLAKE_SIZES, TERMINAL};

/// A letter's lowest row stands this high on its trunk, a whole number of the snow's steps.
const LIFT: f32 = 1.4;
/// A trunk is this wide, three of the snow's steps; a flat cell this thick.
const TRUNK_WIDE: f32 = 0.6;
const TILE: f32 = 0.16;
/// Lying flat, a cell is inset and rounded as the 2D home draws it: a 3px gap and a 2px corner on
/// a 13px pitch.
pub const INSET: f32 = 1.5 / 13.0;
pub const RADIUS: f32 = 2.0 / 13.0;
/// The 3D view looks down this steeply at a point this far in front of the middle line, through a
/// lens this wide up and down; it stands back far enough to show this much either side of that
/// point and above and below it. The flat view looks straight down at the same point and shows a
/// little more.
const ELEVATION: f32 = 0.628;
const TAN_HALF: f32 = 0.268;
const LOOK_Z: f32 = 4.0;
const SHOWN_3D: [f32; 2] = [17.2, 13.0];
const SHOWN_FLAT: [f32; 2] = [19.0, 14.0];
const NEAR: f32 = 1.0;
const FAR: f32 = 1000.0;
/// The field fades into the night from this far to this far, as shares of the 3D view's distance.
const FOG: [f32; 2] = [0.95, 1.9];
/// Seconds a turn between standing and flat takes. Each letter tips over the middle of it, those
/// on the left first: at `PACE` times the turn's progress, less `FIRST` and a share of `SPREAD`
/// by where it stands across the title.
pub const TURN: f32 = 1.1;
const PACE: f32 = 1.6;
const FIRST: f32 = 0.12;
const SPREAD: f32 = 0.36;
/// The ground is a slab this wide and thick.
const FIELD: f32 = 400.0;
const FIELD_THICK: f32 = 0.1;

/// The snow fills a box this far either side, from this far back to this far forward, and this
/// high; it holds at most this many grains before the oldest melt.
const SNOW_X: f32 = 24.0;
const SNOW_Z: [f32; 2] = [-18.5, 21.5];
const SNOW_HIGH: usize = 9;
pub const MOST_GRAINS: usize = 12_000;
/// Flakes let go this many a second, anywhere this far either side and from this far back to this
/// far forward, between these heights; the field opens with this many already down.
pub const RATE: f32 = 10.0;
const SPAWN_X: f32 = 23.0;
const SPAWN_Z: [f32; 2] = [-13.5, 20.5];
const SPAWN_Y: (f32, f32) = (13.0, 17.0);
const PREWARM: usize = 40;
/// A tap lets this many flakes go a little apart across a spot this many cells wide, one after
/// another this many seconds apart, this far above the first thing under it.
const DROPS: usize = 6;
const DROP_SPREAD: f32 = 1.2;
const DROP_EVERY: f32 = 0.08;
const DROP_ABOVE: f32 = 1.5;

/// A leaf as its record reads: the title's column and row, its colours standing and flat.
type RawLeaf = (f32, f32, [Rgb; 2]);

pub struct Home {
    pub sky: Rgb,
    ground: Rgb,
    snow: Rgb,
    trunk: Rgb,
    pub letters: Vec<Letter>,
}

pub struct Letter {
    depth: f32,
    /// Where it tips in the turn's order across the title, 0 at the left.
    order: f32,
    /// Its trunk's place across and height.
    trunk: [f32; 2],
    leaves: Vec<Leaf>,
}

struct Leaf {
    x: f32,
    /// Its middle's height standing, and where it lies flat in depth.
    up: f32,
    flat: f32,
    rgb: [Rgb; 2],
}

/// A camera between the 3D view and the flat one.
pub struct Eye {
    /// World to clip, as a matrix's columns.
    pub matrix: [[f32; 4]; 4],
    at: Vec3,
    /// The rows taking world to view: across, up and toward the eye.
    rows: [Vec3; 3],
    /// How far a clip unit reaches across and up, a cell away.
    reach: [f32; 2],
    /// Where the fog starts and is whole, from the eye.
    pub fog: [f32; 2],
}

impl Home {
    pub fn parse(text: &str) -> Result<Home, String> {
        let (mut sky, mut ground, mut snow, mut trunk) = (None, None, None, None);
        // Each letter's depth and lowest row, and its leaves' column, row and colours.
        let mut raw: Vec<(f32, f32, Vec<RawLeaf>)> = Vec::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["sky", hex] => sky = Some(rgb(hex)?),
                ["ground", hex] => ground = Some(rgb(hex)?),
                ["snow", hex] => snow = Some(rgb(hex)?),
                ["trunk", hex] => trunk = Some(rgb(hex)?),
                ["letter", depth, lowest] => {
                    raw.push((number(depth)?, number(lowest)?, Vec::new()))
                }
                ["leaf", column, row, up, flat] => raw
                    .last_mut()
                    .ok_or("a leaf before any letter")?
                    .2
                    .push((number(column)?, number(row)?, [rgb(up)?, rgb(flat)?])),
                _ => return Err(format!("cannot read {line:?}")),
            }
        }
        let leaves = || raw.iter().flat_map(|l| l.2.iter());
        let span = |f: fn(&RawLeaf) -> f32| {
            leaves()
                .map(f)
                .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let (left, right) = span(|l| l.0);
        let (top, bottom) = span(|l| l.1);
        if left > right || raw.iter().any(|l| l.2.is_empty()) {
            return Err("a letter without leaves".into());
        }
        let middle = [(left + right) / 2.0, (top + bottom) / 2.0];
        let letters = raw
            .iter()
            .map(|(depth, lowest, leaves)| {
                let mut columns: Vec<f32> = leaves.iter().map(|l| l.0).collect();
                columns.sort_by(f32::total_cmp);
                columns.dedup();
                let mid = columns[(columns.len() - 1) / 2];
                let low = leaves
                    .iter()
                    .filter(|l| l.0 == mid)
                    .map(|l| l.1)
                    .fold(f32::MIN, f32::max);
                Letter {
                    depth: *depth,
                    order: (mid - left) / (right - left).max(1.0),
                    trunk: [mid - middle[0], LIFT + lowest - low],
                    leaves: leaves
                        .iter()
                        .map(|&(column, row, rgb)| Leaf {
                            x: column - middle[0],
                            up: LIFT + lowest - row + 0.5,
                            flat: row - middle[1],
                            rgb,
                        })
                        .collect(),
                }
            })
            .collect();
        Ok(Home {
            sky: sky.ok_or("no sky")?,
            ground: ground.ok_or("no ground")?,
            snow: snow.ok_or("no snow")?,
            trunk: trunk.ok_or("no trunk")?,
            letters,
        })
    }

    /// Snow over the field, the letters standing in its way unless the title opens `flat`, and the
    /// flakes of `PREWARM` already down.
    pub fn snowfall(&self, flat: bool, seed: u64) -> Snowfall {
        let mut snow = Snowfall::new(
            [-SNOW_X, 0.0, SNOW_Z[0]],
            [
                (2.0 * SNOW_X) as usize,
                SNOW_HIGH,
                (SNOW_Z[1] - SNOW_Z[0]) as usize,
            ],
            seed,
            snow::SNOW,
            snow::AIR,
            MOST_GRAINS,
            turn(0.0, ELEVATION),
        );
        if !flat {
            for letter in &self.letters {
                letter.stand(&mut snow, true);
            }
        }
        for n in 0..PREWARM {
            let draw = |i: u64| noise(seed, (2 << 32) + n as u64 * 8 + i);
            snow.add(self.flake(
                [
                    (draw(0) * 2.0 - 1.0) * SPAWN_X,
                    between((1.0, SPAWN_Y.1), draw(1)),
                    between((SPAWN_Z[0], SPAWN_Z[1]), draw(2)),
                ],
                0.0,
                draw(3),
                draw(4),
            ));
        }
        snow.settle();
        snow
    }

    /// The `n`th flake of the snow that never ends, letting go `from` seconds on the snow's clock.
    pub fn falling(&self, seed: u64, n: u64, from: f32) -> Flake {
        let draw = |i: u64| noise(seed, (3 << 32) + n * 8 + i);
        self.flake(
            [
                (draw(0) * 2.0 - 1.0) * SPAWN_X,
                between(SPAWN_Y, draw(1)),
                between((SPAWN_Z[0], SPAWN_Z[1]), draw(2)),
            ],
            from,
            draw(3),
            draw(4),
        )
    }

    fn flake(&self, at: Vec3, from: f32, terminal: f32, size: f32) -> Flake {
        Flake {
            at,
            from,
            terminal: between(TERMINAL, terminal),
            held: 0.0,
            size: between(FLAKE_SIZES, size),
        }
    }

    /// The flakes the `n`th tap lets go, `now` seconds into the snow, where it touched the canvas
    /// at `clip`: above the first thing under that point, a letter, snow or the field.
    pub fn dropped(
        &self,
        snow: &Snowfall,
        eye: &Eye,
        clip: [f32; 2],
        seed: u64,
        n: u64,
        now: f32,
    ) -> Vec<Flake> {
        let ray = eye.ray(clip);
        if ray[1] >= 0.0 {
            return Vec::new();
        }
        let mut s = ((SNOW_HIGH as f32 - eye.at[1]) / ray[1]).max(0.0);
        let point = |s: f32| -> Vec3 { std::array::from_fn(|a| eye.at[a] + ray[a] * s) };
        while point(s)[1] > 0.0 && snow.clear(point(s)) {
            s += 0.1;
        }
        let spot = point(s);
        (0..DROPS)
            .map(|k| {
                let draw = |i: u64| noise(seed, (4 << 32) + n * 64 + k as u64 * 8 + i);
                let mut at = [
                    spot[0] + (draw(0) - 0.5) * DROP_SPREAD,
                    spot[1].max(0.0) + DROP_ABOVE,
                    spot[2] + (draw(1) - 0.5) * DROP_SPREAD,
                ];
                while !snow.clear(at) {
                    at[1] += 0.1;
                }
                self.flake(
                    snow.inside(at),
                    now + k as f32 * DROP_EVERY,
                    draw(2),
                    draw(3),
                )
            })
            .collect()
    }

    /// Everything drawn with the title `progress` (0 standing, 1 flat) of the way through its
    /// turn, the snow `between` (0 to 1) of the way to its next tick.
    pub fn pose(&self, progress: f32, snow: &Snowfall, between: f32) -> Vec<Instance> {
        let block = |at: Vec3, size: f32, rgb: Rgb| Instance {
            at,
            size,
            below: 0.0,
            spin: 0.0,
            boxed: 0.0,
            rgb,
            tilt: [0.0; 2],
            thick: 1.0,
        };
        let mut out = vec![Instance {
            tilt: [0.0, -FRAC_PI_2],
            thick: FIELD_THICK / FIELD,
            ..block([0.0, -FIELD_THICK / 2.0, 0.0], FIELD, self.ground)
        }];
        for letter in &self.letters {
            let t = letter.tipped(progress);
            let a = t * FRAC_PI_2;
            // Turned back about the foot of the letter, then drawn to its row of the flat title.
            let place = |x: f32, y: f32, flat: f32| -> Vec3 {
                let z = letter.depth - y * a.sin();
                [
                    x,
                    y * a.cos() + TILE / 2.0 * t,
                    z + (flat - (letter.depth - y)) * t,
                ]
            };
            for leaf in &letter.leaves {
                out.push(Instance {
                    boxed: t,
                    tilt: [0.0, -a],
                    thick: 1.0 - (1.0 - TILE) * t,
                    ..block(
                        place(leaf.x, leaf.up, leaf.flat),
                        1.0,
                        mix_rgb(leaf.rgb[0], leaf.rgb[1], t),
                    )
                });
            }
            // The trunk sinks into the field as its letter tips: a block at its top reaching down.
            let [x, high] = letter.trunk;
            let g = 1.0 - t;
            if g > 0.0 {
                let top = (high - TRUNK_WIDE / 2.0) * g;
                out.push(Instance {
                    below: (high - TRUNK_WIDE) * g,
                    tilt: [0.0, -a],
                    ..block(
                        place(x, top, letter.depth - top),
                        TRUNK_WIDE * g,
                        self.trunk,
                    )
                });
            }
        }
        out.extend(
            snow.grains(between)
                .chain(snow.falling(between))
                .map(|p| Instance {
                    spin: p.spin,
                    tilt: p.tilt,
                    ..block(p.at, p.size, self.snow)
                }),
        );
        out
    }

    /// The camera `progress` (0 the 3D view, 1 flat) of the way between them, on a canvas `aspect`
    /// times as wide as it is high.
    pub fn eye(progress: f32, aspect: f32) -> Eye {
        let distance = |shown: [f32; 2]| (shown[0] / (TAN_HALF * aspect)).max(shown[1] / TAN_HALF);
        let far = distance(SHOWN_3D);
        let d = far + (distance(SHOWN_FLAT) - far) * progress;
        let rows = turn(0.0, ELEVATION + (FRAC_PI_2 - ELEVATION) * progress);
        let at: Vec3 = std::array::from_fn(|a| [0.0, 0.0, LOOK_Z][a] + rows[2][a] * d);
        let dot = |r: Vec3, v: Vec3| r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
        let view = |r: usize| [rows[r][0], rows[r][1], rows[r][2], -dot(rows[r], at)];
        let f = 1.0 / TAN_HALF;
        let (a, b) = (FAR / (NEAR - FAR), NEAR * FAR / (NEAR - FAR));
        let clip: [[f32; 4]; 4] = [
            view(0).map(|v| v * f / aspect),
            view(1).map(|v| v * f),
            {
                let z = view(2);
                [z[0] * a, z[1] * a, z[2] * a, z[3] * a + b]
            },
            view(2).map(|v| -v),
        ];
        Eye {
            matrix: std::array::from_fn(|c| std::array::from_fn(|r| clip[r][c])),
            at,
            rows,
            reach: [TAN_HALF * aspect, TAN_HALF],
            fog: FOG.map(|k| k * far),
        }
    }
}

impl Letter {
    /// How far it has tipped (0 standing, 1 flat) with the title `progress` through its turn.
    pub fn tipped(&self, progress: f32) -> f32 {
        smoothstep(0.0, 1.0, progress * PACE - FIRST - SPREAD * self.order)
    }

    /// Makes it solid to the snow, or air again for the snow on it to fall.
    pub fn stand(&self, snow: &mut Snowfall, up: bool) {
        let [x, high] = self.trunk;
        let h = TRUNK_WIDE / 2.0;
        let mut boxes = vec![([x - h, 0.0, self.depth - h], [x + h, high, self.depth + h])];
        boxes.extend(self.leaves.iter().map(|l| {
            (
                [l.x - 0.5, l.up - 0.5, self.depth - 0.5],
                [l.x + 0.5, l.up + 0.5, self.depth + 0.5],
            )
        }));
        for (lo, hi) in boxes {
            if up {
                snow.fill(lo, hi, |_| true);
            } else {
                snow.open(lo, hi);
            }
        }
    }
}

impl Eye {
    /// The way from the eye through the canvas at `clip`.
    fn ray(&self, [x, y]: [f32; 2]) -> Vec3 {
        std::array::from_fn(|a| {
            -self.rows[2][a]
                + self.rows[0][a] * x * self.reach[0]
                + self.rows[1][a] * y * self.reach[1]
        })
    }

    /// Where a point lands on the canvas, in clip units across and up.
    #[cfg(test)]
    pub fn project(&self, p: Vec3) -> [f32; 2] {
        let m = &self.matrix;
        let c = |r: usize| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
        [c(0) / c(3), c(1) / c(3)]
    }
}

/// Seconds the snow's clock may run in one frame when no one is watching it (a hidden page); the
/// rest is dropped, so the snow goes on from where it was.
pub const CATCH_UP: f32 = 30.0 * TICK;

#[cfg(test)]
mod tests {
    use super::*;

    /// Two letters on two lines: an L, and an i with its dot apart from its stem.
    const TEXT: &str = "sky 000000\nground 111111\nsnow ffffff\ntrunk 884400\n\
        letter -10 4\nleaf 0 2 00ff00 00aa00\nleaf 0 3 00ff00 00aa00\nleaf 0 4 00ff00 00aa00\nleaf 1 4 00ff00 00aa00\n\
        letter 10 8\nleaf 3 6 00ff00 00aa00\nleaf 3 7 00ff00 00aa00\nleaf 3 8 00ff00 00aa00\n";

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn each_letter_stands_on_a_trunk_at_its_depth_and_lies_down_as_its_cells() {
        let home = Home::parse(TEXT).unwrap();
        assert_eq!(home.letters.len(), 2);
        let snow = home.snowfall(false, 1);
        let leaves = |progress: f32| -> Vec<Instance> {
            home.pose(progress, &snow, 1.0)
                .into_iter()
                .filter(|i| i.rgb[1] >= 0xaa && i.rgb[0] == 0)
                .collect()
        };
        let up = leaves(0.0);
        assert_eq!(up.len(), 7);
        let l = &up[..4];
        assert!(
            l.iter().all(|i| i.at[2] == -10.0),
            "the L stands at its depth"
        );
        assert!(near(l[2].at[1], LIFT + 0.5), "its lowest row on its trunk");
        assert!(near(l[0].at[1], LIFT + 2.5));
        assert!(up.iter().all(|i| i.rgb == [0, 0xff, 0]));
        let flat = leaves(1.0);
        // The title spans columns 0 to 3 and rows 2 to 8: its middle is (1.5, 5).
        let at = |i: &Instance, p: Vec3| (0..3).all(|a| near(i.at[a], p[a]));
        assert!(
            at(&flat[0], [-1.5, TILE / 2.0, -3.0]),
            "flat on its row of the title"
        );
        assert!(at(&flat[3], [-0.5, TILE / 2.0, -1.0]));
        assert!(flat
            .iter()
            .all(|i| i.rgb == [0, 0xaa, 0] && i.boxed == 1.0 && near(i.thick, TILE)));
        let trunks = |progress: f32| {
            home.pose(progress, &snow, 1.0)
                .iter()
                .filter(|i| i.rgb == [0x88, 0x44, 0])
                .count()
        };
        assert_eq!(trunks(0.0), 2);
        assert_eq!(trunks(1.0), 0, "the trunks sink away");
    }

    #[test]
    fn the_left_letters_tip_first_and_all_are_down_when_the_turn_is() {
        let home = Home::parse(TEXT).unwrap();
        let [left, right] = [&home.letters[0], &home.letters[1]];
        assert!(left.tipped(0.5) > right.tipped(0.5));
        assert_eq!(left.tipped(0.0), 0.0);
        assert_eq!(right.tipped(1.0), 1.0);
    }

    #[test]
    fn the_flat_view_looks_straight_down_at_the_title_and_the_3d_view_down_at_its_trees() {
        let flat = Home::eye(1.0, 0.46);
        let [a, b] = [
            flat.project([-10.0, 0.0, 0.0]),
            flat.project([10.0, 0.0, 0.0]),
        ];
        assert!(
            (a[1] - b[1]).abs() < 1e-4 && a[0] < -0.4 && b[0] > 0.4,
            "{a:?} {b:?}"
        );
        let far = flat.project([0.0, 0.0, -8.0]);
        assert!(far[1] > 0.0, "the title's top row is up the canvas");
        let tall = Home::eye(0.0, 0.46);
        let [foot, head] = [tall.project([0.0, 0.0, 0.0]), tall.project([0.0, 6.0, 0.0])];
        assert!(head[1] > foot[1], "a tree stands up the canvas");
        assert!(tall.fog[0] > 0.0 && tall.fog[1] > tall.fog[0]);
    }

    #[test]
    fn snow_lies_on_a_standing_letter_and_falls_off_when_it_tips() {
        let home = Home::parse(TEXT).unwrap();
        let mut snow = home.snowfall(false, 7);
        let l = &home.letters[0];
        let above = |snow: &Snowfall| {
            snow.grains(1.0)
                .filter(|p| p.at[2] > -10.6 && p.at[2] < -9.4 && p.at[1] > LIFT + 3.0)
                .count()
        };
        for k in 0..20 {
            snow.add(Flake {
                at: [
                    -1.5 + (k % 4) as f32 * 0.3 - 0.4,
                    8.0 + k as f32 * 0.5,
                    -10.0,
                ],
                from: 0.0,
                terminal: 4.0,
                held: 0.0,
                size: 1.0,
            });
        }
        snow.settle();
        assert!(above(&snow) > 0, "snow lies on the L");
        l.stand(&mut snow, false);
        snow.settle();
        assert_eq!(above(&snow), 0, "and falls when it lies down");
        let grains = snow.grain_count();
        l.stand(&mut snow, true);
        assert_eq!(
            snow.grain_count(),
            grains,
            "standing up again keeps every grain"
        );
    }

    #[test]
    fn a_tap_drops_flakes_above_what_is_under_it_and_old_snow_melts() {
        let home = Home::parse(TEXT).unwrap();
        let mut snow = home.snowfall(false, 3);
        let eye = Home::eye(0.0, 0.46);
        let on_l = eye.project([-1.5, LIFT + 2.5, -10.0]);
        let flakes = home.dropped(&snow, &eye, on_l, 3, 0, 0.0);
        assert_eq!(flakes.len(), DROPS);
        assert!(
            flakes
                .iter()
                .all(|f| snow.clear(f.at) && f.at[1] > LIFT + 3.0 && f.at[1] < LIFT + 7.0),
            "{flakes:?}"
        );
        for n in 0..200 {
            snow.add(home.falling(3, n, n as f32 / RATE));
        }
        snow.advance((25.0 / TICK) as u32);
        let before = snow.grain_count();
        snow.melt(before / 2);
        assert_eq!(snow.grain_count(), before / 2);
        snow.advance((35.0 / TICK) as u32);
        assert!(snow.stopped(), "what is left still rests");
    }
}
