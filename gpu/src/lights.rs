//! The string of lights wound round the tree once it stands. It starts under the star and winds
//! down about the trunk evenly to the lowest tier's hem, on the crown's own surface: at each height
//! and turn a bulb rests just outside the blocks of that row, pushed out past any block that stands
//! in its way. Where an ornament's ball or the star's points stand there, the string passes behind
//! them and has no bulb. Once the tree stands the bulbs come on one after another from the top, each
//! with a pop, and then nothing moves.
//!
//! A string turning once to each tier would pass one side of the tree high on every tier, where the
//! tier is narrow and the one above hides it, and the other side low, on the wide hem against the
//! sky, so the lights would seem to hang to one side. It turns a quarter more often than that, so
//! it passes each side at every height in turn, and starts at whichever of `STARTS` turns about the
//! trunk shows as much of it on the left of the 3D view as on the right.

use crate::intro;
use crate::scene::{Kind, Rgb, Scene, Spot};
use crate::view::{smoothstep, turn, Vec3, PITCH, YAW};
use crate::world::{mix_rgb, Instance, Look, Piece};

/// A bulb is this many cells across (the shader draws its glow round it), and the bulbs lie about
/// this far apart along the string.
const BULB: f32 = 0.4;
const SPACING: f32 = 1.25;
/// A bulb rests this much clear of the blocks, balls and star round it, and is pushed out from the
/// crown's surface at most this far to clear the blocks; a place it cannot clear has no bulb.
const CLEAR: f32 = BULB / 2.0;
const MOST_OUT: f32 = 1.5;
/// Seen from above, the string turns this way going down, `TURNS` times to each tier.
const WIND: f32 = 1.0;
const TURNS: f32 = 1.25;
const STARTS: usize = 12;
/// The bulbs come on a `BEAT` apart from the top, or closer so they all have within `SPREAD`. Each
/// grows in over `BURST` and kicks out to `1 + KICK` times its size, flashing `FLASH` of the way to
/// white, and is still `intro::BALL_POP` after it came on.
const BEAT: f32 = 0.06;
const SPREAD: f32 = 1.5;
const BURST: f32 = 0.06;
const KICK: f32 = 0.6;
const FLASH: f32 = 0.35;
/// Seen flat, a bulb facing the viewer at least this much (the cosine of its turn from them about
/// the axis) whose middle lies on a leaf's cell face on stays as a dot on the tree; the rest fold
/// away with the depth.
const FACING: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulb {
    pub at: Vec3,
    pub rgb: Rgb,
    /// Whether it stays as a dot on the tree in the flat view.
    pub flat: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lights {
    /// From the top of the string to its end.
    pub bulbs: Vec<Bulb>,
}

impl Lights {
    /// The string round the crown of `scene`, clear of its `pieces`, in the scene's colours in turn:
    /// none for a scene without colours for it or without a crown.
    pub fn wound(scene: &Scene, pieces: &[Piece]) -> Lights {
        let crown = Crown::new(scene);
        let tiers = crown.tiers();
        if scene.lights.is_empty() || tiers.is_empty() {
            return Lights::default();
        }
        let others: Vec<&Piece> = pieces
            .iter()
            .filter(|p| matches!(p.look, Look::Ball | Look::Star))
            .collect();
        let behind = |p: Vec3| others.iter().any(|o| o.touches(p, CLEAR));
        let (top, bottom) = (crown.y(tiers[0].0), crown.y(tiers[tiers.len() - 1].1));
        let turns = TURNS * tiers.len() as f32;
        let eye = turn(YAW, PITCH);
        // A string sampled more coarsely puts its bulbs elsewhere and leans otherwise, so each
        // start is wound in full.
        let bulbs = (0..STARTS)
            .map(|k| {
                let start = k as f32 * std::f32::consts::TAU / STARTS as f32;
                let bulbs = crown.wind(scene, &behind, (top, bottom), turns, start);
                (crown.lean(&bulbs, eye).abs(), bulbs)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, bulbs)| bulbs)
            .unwrap_or_default();
        Lights { bulbs }
    }

    /// How far apart the bulbs come on.
    fn beat(&self) -> f32 {
        BEAT.min(SPREAD / self.bulbs.len().saturating_sub(1).max(1) as f32)
    }

    /// Seconds after the tree stands that the last bulb has come on and is still.
    pub fn lit(&self) -> f32 {
        match self.bulbs.len() {
            0 => 0.0,
            n => self.beat() * (n - 1) as f32 + intro::BALL_POP,
        }
    }

    /// The bulbs `since` seconds after the tree stood, `flat` (0 to 1) of the way to the flat view.
    pub fn pose(&self, since: f32, flat: f32, out: &mut Vec<Instance>) {
        for (k, b) in self.bulbs.iter().enumerate() {
            let on = since - self.beat() * k as f32;
            if on.is_nan() || on <= 0.0 {
                continue;
            }
            let kick = intro::kick(on, intro::BALL_POP);
            let shown = if b.flat { 1.0 } else { 1.0 - flat };
            let size = BULB * (smoothstep(0.0, BURST, on) + KICK * kick) * shown;
            if size <= 0.0 {
                continue;
            }
            out.push(Instance {
                at: b.at,
                size,
                below: 0.0,
                spin: 0.0,
                boxed: 0.0,
                rgb: mix_rgb(b.rgb, [255; 3], FLASH * kick.max(0.0)),
                tilt: [0.0; 2],
                thick: 1.0,
                snow: false,
            });
        }
    }
}

/// The crown as the string sees it: how deep each cell's blocks stand in front of the grid and
/// behind it, and each row's run of leaves through the axis.
struct Crown {
    columns: usize,
    rows: usize,
    axis: usize,
    /// Per cell, the blocks reach this far in front and behind; -1 for none.
    deep: Vec<i32>,
    /// Per row, the first and last column of its leaves (or ornaments) that run through the axis.
    runs: Vec<Option<(usize, usize)>>,
}

impl Crown {
    fn new(scene: &Scene) -> Crown {
        let (columns, rows) = (scene.columns, scene.rows);
        let mut deep = vec![-1; columns * rows];
        for row in 0..rows {
            for column in 0..columns {
                let spot = Spot { column, row };
                if scene.cell(spot).is_some_and(|c| c.kind != Kind::Star) {
                    deep[row * columns + column] = (scene.blocks(spot).len() / 2) as i32;
                }
            }
        }
        let leafy = |row: usize, column: usize| {
            scene
                .cell(Spot { column, row })
                .is_some_and(|c| matches!(c.kind, Kind::Leaf | Kind::Ornament))
        };
        let runs = (0..rows)
            .map(|row| {
                (columns > 0 && leafy(row, scene.axis)).then(|| {
                    let start = (0..=scene.axis)
                        .rev()
                        .take_while(|&c| leafy(row, c))
                        .last()
                        .unwrap_or(scene.axis);
                    let end = (scene.axis..columns)
                        .take_while(|&c| leafy(row, c))
                        .last()
                        .unwrap_or(scene.axis);
                    (start, end)
                })
            })
            .collect();
        Crown {
            columns,
            rows,
            axis: scene.axis,
            deep,
            runs,
        }
    }

    /// How far the row's run through the axis reaches from it, in columns.
    fn reach(&self, row: usize) -> Option<usize> {
        self.runs[row].map(|(start, end)| (self.axis - start).max(end - self.axis))
    }

    /// The crown's tiers, from the top, each its first and last row: the rows running through the
    /// axis from the topmost, a new tier where the run steps in sharply under a wider one.
    fn tiers(&self) -> Vec<(usize, usize)> {
        let Some(top) = (0..self.rows).find(|&r| self.runs[r].is_some()) else {
            return Vec::new();
        };
        let mut tiers = vec![(top, top)];
        for row in top + 1..self.rows {
            let (Some(here), Some(above)) = (self.reach(row), self.reach(row - 1)) else {
                break;
            };
            if here < above && (above - here >= 2 || 2 * here <= above) {
                tiers.push((row, row));
            } else {
                tiers.last_mut().unwrap().1 = row;
            }
        }
        tiers
    }

    /// The middle of a row's cells, in the world's height.
    fn y(&self, row: usize) -> f32 {
        self.rows as f32 / 2.0 - row as f32 - 0.5
    }

    /// The row at height `y`, if it is on the grid.
    fn row(&self, y: f32) -> Option<usize> {
        let r = (self.rows as f32 / 2.0 - y).floor();
        (r >= 0.0 && r < self.rows as f32).then_some(r as usize)
    }

    /// The point `out` cells from the axis at height `y`, turned `theta` from the front.
    fn toward(&self, y: f32, theta: f32, out: f32) -> Vec3 {
        let x = self.axis as f32 + 0.5 - self.columns as f32 / 2.0;
        [x + out * theta.sin(), y, out * theta.cos()]
    }

    /// The string from `top` to `bottom` turning `turns` times from `start`, its bulbs clear of
    /// the blocks and not `behind` a ball or the star.
    fn wind(
        &self,
        scene: &Scene,
        behind: &dyn Fn(Vec3) -> bool,
        (top, bottom): (f32, f32),
        turns: f32,
        start: f32,
    ) -> Vec<Bulb> {
        let apart = |a: Vec3, b: Vec3| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        let mut bulbs: Vec<Bulb> = Vec::new();
        let mut turned: f32 = 0.0;
        loop {
            let f = (turned / (std::f32::consts::TAU * turns)).min(1.0);
            let y = top + (bottom - top) * f;
            let theta = start + WIND * f * std::f32::consts::TAU * turns;
            let out = self.surface(y, theta) + CLEAR;
            // The next bulb rests at the first place along the string far enough from the last
            // one, measured straight, so a string that steps in and out round the blocks' corners
            // does not crowd its bulbs there.
            let far = |at: Vec3| bulbs.last().is_none_or(|b| apart(b.at, at) >= SPACING);
            if far(self.toward(y, theta, out)) {
                let rest = (0..=(MOST_OUT / 0.02) as usize)
                    .map(|k| self.toward(y, theta, out + k as f32 * 0.02))
                    .find(|&at| !self.blocked(at))
                    .filter(|&at| !behind(at) && far(at));
                if let Some(at) = rest {
                    bulbs.push(Bulb {
                        at,
                        rgb: scene.lights[bulbs.len() % scene.lights.len()],
                        flat: theta.cos() >= FACING && self.covers(at),
                    });
                }
            }
            if f >= 1.0 {
                break;
            }
            turned += 0.05 / out.max(0.5);
        }
        bulbs
    }

    /// How far the bulbs the 3D view shows lie to the right of the trunk rather than the left,
    /// from -1 (all left) to 1, each weighed by how far out it lies on the screen.
    fn lean(&self, bulbs: &[Bulb], eye: [[f32; 3]; 3]) -> f32 {
        let axis = self.axis as f32 + 0.5 - self.columns as f32 / 2.0;
        let (mut right, mut all) = (0.0, 0.0);
        for b in bulbs.iter().filter(|b| self.seen(b.at, eye[2])) {
            let off = (b.at[0] - axis) * eye[0][0] + b.at[2] * eye[0][2];
            right += off;
            all += off.abs();
        }
        right / all.max(1e-3)
    }

    /// Whether no block stands between the point and the eye, which lies far off toward `back`.
    fn seen(&self, p: Vec3, back: Vec3) -> bool {
        let (columns, rows) = (self.columns as f32, self.rows as f32);
        (1..)
            .map(|k| CLEAR + 0.1 * k as f32)
            .map(|t| std::array::from_fn::<f32, 3, _>(|a| p[a] + back[a] * t))
            .take_while(|q| q[1] < rows / 2.0 && q[0].abs() < columns / 2.0 && q[2].abs() < columns)
            .all(|q| {
                let column = (q[0] + columns / 2.0).floor() as usize;
                let row = (rows / 2.0 - q[1]).floor();
                row < 0.0
                    || self.deep[row as usize * self.columns + column] < q[2].round().abs() as i32
            })
    }

    /// Whether the point lies on a leaf's or an ornament's cell face on.
    fn covers(&self, p: Vec3) -> bool {
        let c = (p[0] + self.columns as f32 / 2.0).floor();
        self.row(p[1]).is_some_and(|row| {
            c >= 0.0
                && c < self.columns as f32
                && self.runs[row].is_some_and(|(start, end)| (start..=end).contains(&(c as usize)))
        })
    }

    /// Whether a block of the row's run through the axis holds the point.
    fn holds(&self, row: usize, p: Vec3) -> bool {
        let Some((start, end)) = self.runs[row] else {
            return false;
        };
        let c = (p[0] + self.columns as f32 / 2.0).floor();
        c >= start as f32
            && c <= end as f32
            && self.deep[row * self.columns + c as usize] >= p[2].round().abs() as i32
    }

    /// How far from the axis, at height `y` and turned `theta` from the front, the run of blocks
    /// through the axis ends. Out from the axis a ray leaves those blocks once and for all, as each
    /// column's blocks reach no further out than its neighbour's nearer the axis.
    fn surface(&self, y: f32, theta: f32) -> f32 {
        let Some(row) = self.row(y) else {
            return 0.0;
        };
        let (mut inside, mut step) = (0.0, 0.25);
        while self.holds(row, self.toward(y, theta, inside + step)) {
            inside += step;
        }
        for _ in 0..6 {
            step /= 2.0;
            if self.holds(row, self.toward(y, theta, inside + step)) {
                inside += step;
            }
        }
        inside + step
    }

    /// Whether any block lies nearer the point than `CLEAR`.
    fn blocked(&self, p: Vec3) -> bool {
        let c = (p[0] + self.columns as f32 / 2.0).floor() as i64;
        let r = (self.rows as f32 / 2.0 - p[1]).floor() as i64;
        let z = p[2].round() as i64;
        for row in r - 1..=r + 1 {
            for column in c - 1..=c + 1 {
                if row < 0 || column < 0 || row >= self.rows as i64 || column >= self.columns as i64
                {
                    continue;
                }
                let deep = self.deep[row as usize * self.columns + column as usize] as i64;
                for depth in (z - 1).max(-deep)..=(z + 1).min(deep) {
                    let centre = [
                        column as f32 + 0.5 - self.columns as f32 / 2.0,
                        self.rows as f32 / 2.0 - row as f32 - 0.5,
                        depth as f32,
                    ];
                    let apart = (0..3)
                        .map(|a| ((p[a] - centre[a]).abs() - 0.5).max(0.0).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    if apart < CLEAR - 1e-4 {
                        return true;
                    }
                }
            }
        }
        false
    }
}
