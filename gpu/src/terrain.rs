//! The ground the tree stands on in the 3D view: a column of blocks a cell across on every cell of
//! the snow's footprint, so the ground ends just where the snow can lie, earth under a fringe of
//! grass. Away from the tree the columns rise into low hills, up to `HIGHEST` cells, as two octaves
//! of value noise from the scene's seed make them, so every tree gets its own; neighbouring columns
//! differ by a cell at most, so the hills climb in steps. Under the crown the ground lies level,
//! and no column rises high enough to hide the trunk or the lowest leaves from the 3D view. The
//! tops' grass comes in patches of a few shades, from a third, slower noise; the earth shows on the
//! steps' sides and the ground's cut edge.

use crate::scene::Rgb;
use crate::view::{smoothstep, Vec3, PITCH, YAW};
use crate::world::{noise, slab, Instance};

/// The highest a column rises above the floor, in cells.
pub const HIGHEST: u8 = 3;
/// The hills' two octaves: their wavelengths in cells, the second at half the first's strength.
const WAVES: [f32; 2] = [10.0, 4.0];
/// The noise's middle stretch, of this much each side of a half, spans the heights; past it they
/// stay at none or the highest.
const CONTRAST: f32 = 0.3;
/// The grass's patches: their wavelength, and how near its middle the noise takes the main shade,
/// which then covers a little over half the tops.
const PATCHES: f32 = 6.0;
const MAIN: f32 = 0.2;
/// The ground lies level this far beyond the crown's reach, then rises to its full height over
/// `RISE`.
const MARGIN: f32 = 1.0;
const RISE: f32 = 4.0;
/// The earth reaches this far below the floor under the grass block of a column of no height, so
/// the ground's edge shows a cut side.
const BASE: f32 = 1.0;
/// How far down a grass block's side its grass reaches, over the earth.
const FRINGE: f32 = 0.3;

/// A cell of the ground's cut is a plate this thick on its front face, as a share of its side.
const PLATE: f32 = 0.1;
/// Rows of earth the flat view shows under the grass.
// ponytail: a fixed count that outreaches any phone's canvas below the grid; ask the canvas for
// its bottom edge if a taller one ever shows the cut's end.
const FLAT_ROWS: usize = 32;

/// The noise's uses, apart from those of the rest of the world.
const USE: u64 = 7 << 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    /// The footprint's low corner across and in depth, in cells, on cells' edges, and how many
    /// columns it is across and deep.
    corner: [f32; 2],
    size: [usize; 2],
    /// The top of a column of no height.
    floor: f32,
    /// Each column's height above the floor in cells, and its grass, across fastest.
    heights: Vec<u8>,
    tops: Vec<Rgb>,
    earth: Rgb,
}

impl Terrain {
    /// The ground over `size` columns from `corner`, its floor at `floor`, from `seed`: level under a
    /// crown that reaches `crown` cells from the axis and a little beyond, and no column higher than
    /// `most` says for its middle (across and in depth), in cells. Its tops take `grass` in patches,
    /// the first the most.
    #[allow(clippy::too_many_arguments)]
    pub fn raised(
        corner: [f32; 2],
        size: [usize; 2],
        floor: f32,
        seed: u64,
        crown: f32,
        most: impl Fn([f32; 2]) -> f32,
        grass: &[Rgb],
        earth: Rgb,
    ) -> Terrain {
        let level = crown + MARGIN;
        let centre = |i: usize, k: usize| [corner[0] + i as f32 + 0.5, corner[1] + k as f32 + 0.5];
        let mut heights = Vec::with_capacity(size[0] * size[1]);
        let mut tops = Vec::with_capacity(size[0] * size[1]);
        for k in 0..size[1] {
            for i in 0..size[0] {
                let [x, z] = centre(i, k);
                let hills =
                    (value(seed, 0, x, z, WAVES[0]) + 0.5 * value(seed, 1, x, z, WAVES[1])) / 1.5;
                let away = smoothstep(level, level + RISE, x.hypot(z));
                let tall = ((hills - 0.5 + CONTRAST) / (2.0 * CONTRAST)).clamp(0.0, 1.0) * away;
                let high = (tall * (HIGHEST as f32 + 1.0)).floor().min(HIGHEST as f32);
                heights.push(high.min(most([x, z]).floor()).max(0.0) as u8);
                let patch = value(seed, 2, x, z, PATCHES) - 0.5;
                tops.push(match grass.len() {
                    _ if patch.abs() < MAIN => grass[0],
                    1 => grass[0],
                    2 => grass[1],
                    _ if patch < 0.0 => grass[1],
                    _ => grass[2],
                });
            }
        }
        // Lowering only, so no column rises past what it may: each at most a cell over the lower of
        // its neighbours across and in depth, in a pass each way.
        let at = |i: usize, k: usize| k * size[0] + i;
        for k in 0..size[1] {
            for i in 0..size[0] {
                let mut h = heights[at(i, k)];
                if i > 0 {
                    h = h.min(heights[at(i - 1, k)] + 1);
                }
                if k > 0 {
                    h = h.min(heights[at(i, k - 1)] + 1);
                }
                heights[at(i, k)] = h;
            }
        }
        for k in (0..size[1]).rev() {
            for i in (0..size[0]).rev() {
                let mut h = heights[at(i, k)];
                if i + 1 < size[0] {
                    h = h.min(heights[at(i + 1, k)] + 1);
                }
                if k + 1 < size[1] {
                    h = h.min(heights[at(i, k + 1)] + 1);
                }
                heights[at(i, k)] = h;
            }
        }
        Terrain {
            corner,
            size,
            floor,
            heights,
            tops,
            earth,
        }
    }

    /// The height above the floor, in cells, of the column over a point across and in depth; none
    /// off the footprint.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let i = (x - self.corner[0]).floor();
        let k = (z - self.corner[1]).floor();
        if i < 0.0 || k < 0.0 || i >= self.size[0] as f32 || k >= self.size[1] as f32 {
            return 0.0;
        }
        f32::from(self.heights[k as usize * self.size[0] + i as usize])
    }

    /// Every column: its middle across and in depth, its height above the floor and its grass.
    pub fn columns(&self) -> impl Iterator<Item = ([f32; 2], u8, Rgb)> + '_ {
        (0..self.size[1]).flat_map(move |k| {
            (0..self.size[0]).map(move |i| {
                let n = k * self.size[0] + i;
                (
                    [
                        self.corner[0] + i as f32 + 0.5,
                        self.corner[1] + k as f32 + 0.5,
                    ],
                    self.heights[n],
                    self.tops[n],
                )
            })
        })
    }

    /// The footprint's two corners across and in depth.
    pub fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        (
            self.corner,
            [
                self.corner[0] + self.size[0] as f32,
                self.corner[1] + self.size[1] as f32,
            ],
        )
    }

    /// The ground's height above the floor over a point across and in depth, smoothly between the
    /// columns' middles, so what follows it moves on without a jump; none past the footprint's
    /// outer middles but as the outer columns stand.
    pub fn smooth_height(&self, x: f32, z: f32) -> f32 {
        let [across, deep] = self.size;
        let u = (x - self.corner[0] - 0.5).clamp(0.0, (across - 1) as f32);
        let v = (z - self.corner[1] - 0.5).clamp(0.0, (deep - 1) as f32);
        let (i, k) = (u.floor() as usize, v.floor() as usize);
        let (s, t) = (u - i as f32, v - k as f32);
        let h = |i: usize, k: usize| {
            f32::from(self.heights[k.min(deep - 1) * across + i.min(across - 1)])
        };
        let near = h(i, k) + (h(i + 1, k) - h(i, k)) * s;
        let far = h(i, k + 1) + (h(i + 1, k + 1) - h(i, k + 1)) * s;
        near + (far - near) * t
    }

    /// The top of a column of no height.
    pub fn floor(&self) -> f32 {
        self.floor
    }

    /// The columns as blocks, each risen `rise` of its way (0 to a little over 1) given how far its
    /// middle lies from the axis, and the whole `whole` of its size (1, or less as it folds away into
    /// the foot of the trunk). A column rises from the bottom of the ground, earth under a fringe of
    /// grass, as a grass block's side shows. The 3D view sees a column's sides toward it only where
    /// it stands over the next column that way, on the ground's edges, or while the ground rises;
    /// elsewhere a column is one block of its grass, its sides hidden.
    ///
    /// A finger lays the view `lay` of the way flat, and the ground turns into its own cut, seen
    /// from the front, without leaving, its hills as they stand (those nearer than the tree stand
    /// before the foot of its trunk): it comes up with the trunk's foot so its floor lies at
    /// `edge`, where the flat trunk ends, its grass thickens to a cell and its earth deepens past
    /// the canvas's bottom edge. The faces it shows the front take on cells, a row of grass over
    /// rows of earth, `boxed` as the tree's cells are: the front columns' as far down as the
    /// earth has come, and of a column behind what stands over those nearer. Nearly flat, the
    /// columns draw in, each where it stands, and the cells are the ground.
    pub fn pose(
        &self,
        rise: impl Fn(f32) -> f32,
        whole: f32,
        [lay, edge]: [f32; 2],
        out: &mut Vec<Instance>,
    ) {
        if whole <= 0.0 {
            return;
        }
        let up = lay * (edge - self.floor);
        let fringe = FRINGE + (1.0 - FRINGE) * smoothstep(0.0, 0.4, lay);
        let bottom = self.floor - 1.0 - BASE - FLAT_ROWS as f32 * lay * lay;
        let side = whole * (1.0 - smoothstep(0.75, 1.0, lay));
        let foot = [0.0, self.floor, 0.0];
        let fold =
            |p: Vec3| -> Vec3 { std::array::from_fn(|a| foot[a] + (p[a] - foot[a]) * whole) };
        let [across, deep] = self.size;
        for (n, ([x, z], high, grass)) in self.columns().enumerate() {
            let risen = rise(x.hypot(z));
            if risen <= 0.0 {
                continue;
            }
            let tall = (self.floor + f32::from(high) - bottom) * risen;
            let (i, k) = (n % across, n / across);
            if side > 0.0 {
                let shows = risen < 1.0
                    || lay > 0.0
                    || i + 1 == across
                    || k + 1 == deep
                    || self.heights[n + 1] < high
                    || self.heights[n + across] < high;
                let top = if shows { tall.min(fringe) } else { tall };
                let at = |y: f32| {
                    let [x, y, z] = fold([x, y, z]);
                    [x, y + up, z]
                };
                out.push(slab(at(bottom + tall), side, top * whole, grass));
                if top < tall {
                    out.push(slab(
                        at(bottom + tall - top),
                        side,
                        (tall - top) * whole,
                        self.earth,
                    ));
                }
            }
            // From the front a column shows down to the highest column before it: all of the
            // front one, and of the rest what stands over those nearer.
            if lay > 0.0 {
                let ahead = (k + 1..deep).map(|k| self.heights[k * across + i]).max();
                let rows = match ahead {
                    None => FLAT_ROWS + 1,
                    Some(ahead) => high.saturating_sub(ahead) as usize,
                };
                let shown = smoothstep(0.0, 0.4, lay);
                let front = z + 0.5 + PLATE / 2.0;
                for row in 0..rows {
                    let size = (tall - row as f32).clamp(0.0, 1.0) * shown;
                    if size <= 0.0 {
                        break;
                    }
                    out.push(Instance {
                        at: [x, bottom + tall + up - 0.5 - row as f32, front],
                        size,
                        below: 0.0,
                        spin: 0.0,
                        boxed: lay,
                        rgb: if row == 0 { grass } else { self.earth },
                        tilt: [0.0; 2],
                        thick: PLATE,
                        snow: false,
                    });
                }
            }
        }
    }
}

/// Value noise: from `seed`'s values at the corners of a lattice `wave` cells apart, its `octave`'s
/// own, smoothly between them; 0 to 1.
fn value(seed: u64, octave: u64, x: f32, z: f32, wave: f32) -> f32 {
    let (u, v) = (x / wave, z / wave);
    let (i, k) = (u.floor(), v.floor());
    let corner = |di: i64, dk: i64| {
        let (i, k) = ((i as i64 + di + 1024) as u64, (k as i64 + dk + 1024) as u64);
        noise(seed, USE + (octave << 32) + (i << 16) + k)
    };
    let (s, t) = (smooth(u - i), smooth(v - k));
    let near = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * s;
    let far = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * s;
    near + (far - near) * t
}

fn smooth(x: f32) -> f32 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// How high above the floor a column of ground over `column` (its middle across and in depth) may
/// rise without hiding any of these boxes (centre and half size) from the 3D view, which looks down
/// at `PITCH` from the front right. A line of sight from a box's bottom toward the eye rises as it
/// comes nearer; the column may stand up to where the lowest such line first passes over it.
pub fn in_sight(column: [f32; 2], floor: f32, boxes: &[(Vec3, Vec3)]) -> f32 {
    let toward = [YAW.sin(), YAW.cos()];
    let climb = PITCH.tan();
    let mut most = f32::INFINITY;
    for (c, h) in boxes {
        // From the box's footprint, the column's: offsets along `toward` that bring the two to meet.
        let mut enter = f32::NEG_INFINITY;
        let mut leave = f32::INFINITY;
        let mut meets = true;
        for (a, w) in [(0, 0), (2, 1)] {
            let (lo, hi) = (column[w] - 0.5 - h[a] - c[a], column[w] + 0.5 + h[a] - c[a]);
            if toward[w].abs() < 1e-6 {
                meets &= lo <= 0.0 && 0.0 <= hi;
                continue;
            }
            let (t0, t1) = (lo / toward[w], hi / toward[w]);
            enter = enter.max(t0.min(t1));
            leave = leave.min(t0.max(t1));
        }
        if meets && enter <= leave && leave > 0.0 {
            most = most.min(c[1] - h[1] - floor + climb * enter.max(0.0));
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: [Rgb; 3] = [[0x4a, 0x5f, 0x5a], [0x43, 0x56, 0x50], [0x52, 0x68, 0x61]];
    const EARTH: Rgb = [0x4a, 0x3f, 0x3a];

    fn ground(seed: u64) -> Terrain {
        Terrain::raised(
            [-12.5, -10.5],
            [25, 21],
            -8.0,
            seed,
            3.0,
            |_| f32::INFINITY,
            &GRASS,
            EARTH,
        )
    }

    fn heights(t: &Terrain) -> Vec<u8> {
        t.columns().map(|(_, h, _)| h).collect()
    }

    #[test]
    fn the_same_seed_raises_the_same_hills_and_another_seed_others() {
        assert_eq!(ground(5), ground(5));
        let seeds: Vec<Vec<u8>> = (1..=6).map(|s| heights(&ground(s))).collect();
        for (a, x) in seeds.iter().enumerate() {
            for y in &seeds[a + 1..] {
                assert_ne!(x, y);
            }
        }
    }

    #[test]
    fn the_hills_climb_a_cell_at_a_time_up_to_the_highest_and_lie_level_near_the_axis() {
        let mut seen = [0usize; HIGHEST as usize + 1];
        for seed in 1..=20 {
            let t = ground(seed);
            let [across, deep] = t.size;
            for ([x, z], h, _) in t.columns() {
                seen[h as usize] += 1;
                if x.hypot(z) <= 4.0 {
                    assert_eq!(h, 0, "level near the axis");
                }
                for [dx, dz] in [[1.0, 0.0], [0.0, 1.0]] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < t.corner[0] + across as f32 && nz < t.corner[1] + deep as f32 {
                        let next = t.height(nx, nz) as i32;
                        assert!((next - h as i32).abs() <= 1, "{x},{z}: {h} beside {next}");
                    }
                }
            }
        }
        // Every height shows somewhere, the highest in a fair share of the hills.
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }

    #[test]
    fn no_column_rises_past_what_it_may() {
        let t = Terrain::raised(
            [-12.5, -10.5],
            [25, 21],
            -8.0,
            3,
            0.0,
            |[x, _]| if x > 0.0 { 1.4 } else { f32::INFINITY },
            &GRASS,
            EARTH,
        );
        assert!(t.columns().all(|([x, _], h, _)| x <= 0.0 || h <= 1));
        assert!(t.columns().any(|([x, _], h, _)| x <= 0.0 && h > 1));
    }

    #[test]
    fn the_grass_lies_in_patches_of_its_shades() {
        let (mut count, mut same, mut pairs) = ([0usize; 3], 0, 0);
        for seed in 1..=20 {
            let t = ground(seed);
            let tops: Vec<Rgb> = t.columns().map(|(_, _, g)| g).collect();
            for g in &tops {
                count[GRASS.iter().position(|s| s == g).unwrap()] += 1;
            }
            // Patches, not speckle: most columns share their grass with the next one across.
            let [across, _] = t.size;
            for n in (0..tops.len() - 1).filter(|&n| (n + 1) % across != 0) {
                pairs += 1;
                same += usize::from(tops[n] == tops[n + 1]);
            }
        }
        assert!(count[1] > 0 && count[2] > 0, "{count:?}");
        assert!(
            count[0] > count[1] + count[2],
            "the first the most: {count:?}"
        );
        assert!(same * 10 > pairs * 8, "{same} of {pairs}");
    }

    #[test]
    fn a_column_may_stand_only_below_the_line_of_sight_to_what_is_behind_it() {
        // A block a cell across standing on the floor at the axis.
        let trunk = [([0.0, -7.5, 0.0], [0.5; 3])];
        let toward = [YAW.sin(), YAW.cos()];
        let ahead = |d: f32| [toward[0] * d, toward[1] * d];
        // Right in front of it, a column may not rise at all; farther off, a line rising at the
        // view's pitch.
        assert!(in_sight(ahead(1.0), -8.0, &trunk).abs() < 1e-5);
        let far = in_sight(ahead(6.0), -8.0, &trunk);
        assert!(far > 1.0 && far < 6.0 * PITCH.tan(), "{far}");
        // Behind it, or off to the side, nothing in sight is hidden.
        assert_eq!(in_sight(ahead(-3.0), -8.0, &trunk), f32::INFINITY);
        assert_eq!(in_sight([4.0, -3.0], -8.0, &trunk), f32::INFINITY);
    }
}
