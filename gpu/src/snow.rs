//! Snow that settles on the tree. A flake is a crystal of small cubes, a plate one cube thick in
//! one of a few simple patterns, its cubes a step of a grid `SPLIT` times finer than the cells
//! apart. It faces the viewer, turning in its plane and fluttering, as it falls through the air as
//! snow does: gravity pulls it until the air holds it to a slow speed of its own, and the wind,
//! gusts that change strength and direction with each flake's own sway on top, pushes it across
//! and in depth. It falls until it would touch the tree, the ground or snow already lying there;
//! then its cubes come apart where they are, each to a step of the grid, as grains of snow, and
//! the wind no longer moves them. Grains move like falling sand, only stickier: one with nothing under it drops; one
//! resting on something may slide down beside it, but only now and then, only a few times after it
//! lands, and seldom at all where it touches the tree. So snow heaps up steeper than sand would,
//! clings to the branches and spills over their ends to the tiers below and the ground.
//!
//! Every move takes a grain one step down, so the snow comes to rest. It runs in fixed ticks from
//! its own seed, so a run is the same at any frame rate. Units are cells, from the world's origin;
//! times are seconds since the snow began. Inside, the snow keeps to its own unit of `SPLIT` steps,
//! which a scene may lay smaller than a cell (`Snowfall::with_split`): a crystal, a grain and how
//! fast they go are the same in that unit whatever the scene, so they look as large on any tree.

pub type Vec3 = [f32; 3];
/// A turn as the rows of its matrix.
pub type Turn = [[f32; 3]; 3];

/// The grid is this many steps to a cell.
pub const SPLIT: usize = 5;
const STEP: f32 = 1.0 / SPLIT as f32;
/// A grain's size, in cells, lying; in the air a little smaller, so the gaps between them show.
pub const GRAIN: f32 = STEP;
pub const FLYING: f32 = 0.8 * GRAIN;
/// A crystal's cubes, across and up its plate in steps from its middle, which are the grains it
/// breaks into: six arms, a cross with dots at its corners, and a star of dots.
pub const GRAINS_PER_FLAKE: usize = 13;
const PATTERNS: [[[i8; 2]; GRAINS_PER_FLAKE]; 3] = [
    // X . . . X
    // . X . X .
    // X X X X X
    // . X . X .
    // X . . . X
    [
        [-2, 2],
        [2, 2],
        [-1, 1],
        [1, 1],
        [-2, 0],
        [-1, 0],
        [0, 0],
        [1, 0],
        [2, 0],
        [-1, -1],
        [1, -1],
        [-2, -2],
        [2, -2],
    ],
    // X . X . X
    // . . X . .
    // X X X X X
    // . . X . .
    // X . X . X
    [
        [-2, 2],
        [0, 2],
        [2, 2],
        [0, 1],
        [-2, 0],
        [-1, 0],
        [0, 0],
        [1, 0],
        [2, 0],
        [0, -1],
        [-2, -2],
        [0, -2],
        [2, -2],
    ],
    // X . X . X
    // . X . X .
    // X . X . X
    // . X . X .
    // X . X . X
    [
        [-2, 2],
        [0, 2],
        [2, 2],
        [-1, 1],
        [1, 1],
        [-2, 0],
        [0, 0],
        [2, 0],
        [-1, -1],
        [1, -1],
        [-2, -2],
        [0, -2],
        [2, -2],
    ],
];
/// The farthest, in cells, a grown crystal's cubes reach from its middle across, up or in depth:
/// its corner cubes, two steps each way at the widest spacing (1.2 steps), 3.39 steps, and half a
/// cube's diagonal, 0.69.
pub const REACH: f32 = 4.1 * STEP;
/// A crystal that lets go from nothing grows from this share of its size.
const SPECK: f32 = 0.3;
pub const TICK: f32 = 1.0 / 30.0;
/// A flake moves at most this many cells a tick each way, so it cannot pass a grain's step unseen.
const FASTEST: f32 = 0.9 * STEP;
/// A grain that falls this many steps before it lands may slide afresh.
const FRESH_FALL: u8 = 2;
/// A landed crystal's grains take this many ticks to go from where they were in it to their steps,
/// and to lie square.
const SCATTER: u32 = 9;
/// A grain with nothing under it falls as a flake does, speeding up from rest under gravity to
/// this many cells a second; one that slides off what it rests on goes over the edge this fast,
/// then falls. Either way it goes a step at most in a tick, and is drawn on its way.
const GRAIN_TERMINAL: f32 = 4.5;
const SLIDE: f32 = 2.0;
const DOWN: [i8; 3] = [0, -1, 0];
/// A grain that has lain still this many ticks with snow, the tree or the ground on every face
/// bakes. The snow looks for such grains this often.
const BAKE_AFTER: u32 = 30;
const SWEEP: u32 = 30;
/// Snow lies at most this many steps deep on the tree before the bottom of its heap melts.
const PERCHED: i64 = 3 * SPLIT as i64;
/// Grain ids kept free for baked snow to wake into.
const HEADROOM: usize = 4096;
const FACES: [[i64; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viscosity {
    /// The chance in a tick that a grain resting on something slides down beside it.
    pub slide: f32,
    /// How many times a grain may slide after it lands.
    pub budget: u8,
    /// The chance that a grain landing against the tree or the ground stays where it lands.
    pub cling: f32,
}

pub const SNOW: Viscosity = Viscosity {
    slide: 0.3,
    budget: 3,
    cling: 0.6,
};

/// The air a flake falls through: gravity, in cells a second squared, and how hard the gusts and
/// each flake's sway blow at most, in cells a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    pub gravity: f32,
    pub gust: f32,
    pub sway: f32,
}

pub const AIR: Air = Air {
    gravity: 12.0,
    gust: 1.6,
    sway: 0.9,
};

/// Gusts are this many waves each way, slow enough to last seconds; a flake sways faster.
const WAVES: usize = 3;
const GUST_RATES: (f32, f32) = (0.15, 0.8);
const SWAY_RATES: (f32, f32) = (1.5, 3.5);
/// A falling crystal turns in its plane at a speed between these, either way, in radians a second,
/// and flutters back and forth about an axis in its plane by up to an angle between these, as often
/// as a rate between these.
const SPINS: (f32, f32) = (0.8, 2.4);
const TIPS: (f32, f32) = (0.25, 0.6);
const TIP_RATES: (f32, f32) = (1.5, 3.2);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flake {
    /// Where its centre is when it lets go, `from` seconds after the snow began.
    pub at: Vec3,
    pub from: f32,
    /// How fast it falls in still air, in cells a second.
    pub terminal: f32,
    /// How wide it is as it lets go, the square it was, from which it grows to its size over
    /// `GROW`; 0 to grow from a speck.
    pub held: f32,
    /// Its cubes' spacing, as a share of the grid's step.
    pub size: f32,
    /// A steady breeze across and in depth that it falls with as well as the wind, in the snow's
    /// unit a second as `terminal` is; none for most.
    pub drift: [f32; 2],
}

const GROW: f32 = 0.5;

/// One of a flake's cubes as it is drawn: a small block, turned about the vertical by `spin`,
/// then tipped by `tilt[1]` about the level axis `tilt[0]` radians round from across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: Vec3,
    pub size: f32,
    pub spin: f32,
    pub tilt: [f32; 2],
}

/// A falling crystal's pattern, and how it turns and flutters: radians a second in its plane from
/// where it starts, then the axis in its plane it flutters about, how far at most and how fast.
#[derive(Clone, Copy, Debug)]
struct Tumble {
    pattern: usize,
    spin: f32,
    turned: f32,
    axis: f32,
    tip: f32,
    rate: f32,
}

#[derive(Clone, Copy, Debug)]
struct Falling {
    flake: Flake,
    at: Vec3,
    /// Where it was a tick earlier, to draw it on its way.
    was: Vec3,
    velocity: Vec3,
    /// Its sway's rate and phase across, then in depth.
    sway: [f32; 4],
    tumble: Tumble,
    landed: bool,
}

/// A piece of snow as the tests follow it: a crystal's cube, by its flake and place in it, or a
/// grain, by the order grains came.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Cube(usize, usize),
    Grain(usize),
}

const EMPTY: u16 = 0;
const SOLID: u16 = 1;
/// The box's sides stop snow, but nothing clings to them as it does to the tree.
const WALL: u16 = 2;
/// Snow covered on every face: no grain of its own and never drawn, but it holds snow up as a
/// grain at rest does, and it wakes into a grain where it lies as soon as a face opens.
const BAKED: u16 = 3;
const FIRST_GRAIN: u16 = 4;

#[derive(Clone, Copy, Debug)]
struct Grain {
    at: [u16; 3],
    /// The step it is on its way to, below or beside, how much of the way it has come, and how
    /// fast it goes, in cells a second. It holds its own step until it gets there.
    going: Option<[i8; 3]>,
    part: f32,
    speed: f32,
    /// Where it was drawn a tick earlier, to draw it on its way.
    was: Vec3,
    budget: u8,
    /// Steps fallen since it last rested; a new grain counts as having fallen.
    fell: u8,
    awake: bool,
    /// The tick it last woke on.
    since: u32,
    /// Which grain it is, for the tests, which follow it as the others bake and wake.
    #[cfg(test)]
    serial: usize,
    /// How it was in its crystal when the crystal landed, its place there as it lay from the middle
    /// of the step it was given, and on which tick.
    clumped: Option<(Piece, u32)>,
}

#[derive(Clone)]
pub struct Snowfall {
    /// The low corner, in the snow's own unit, which is `1 / scale` cells.
    origin: Vec3,
    scale: f32,
    size: [usize; 3],
    cells: Vec<u16>,
    /// The lowest solid step in each column across and deep, to tell snow on the tree from snow on
    /// the ground.
    lowest: Vec<u16>,
    grains: Vec<Grain>,
    /// How many steps hold baked snow, and how many of those lie on the tree.
    baked: usize,
    baked_on_tree: usize,
    /// How many steps high snow may lie on the ground before the bottom of its heap melts; any if
    /// `u16::MAX`.
    deepest: u16,
    /// The heaps, by the step they stand on, that came to stand too high.
    deep: Vec<[u16; 3]>,
    flakes: Vec<Falling>,
    awake: Vec<usize>,
    ticks: u32,
    /// The tick the last flake landed on.
    landing: Option<u32>,
    rng: u64,
    viscosity: Viscosity,
    air: Air,
    /// Each gust wave's share, rate and phase, across then in depth.
    gusts: [[[f32; 3]; WAVES]; 2],
    most: usize,
    /// Which way the crystals face: the rows take the world to the viewer's right, up and eye.
    facing: Turn,
    /// For each crystal that came apart, how far its nearest cube was from anything then, and which
    /// flake it was and which grains it became.
    #[cfg(test)]
    pub gaps: Vec<f32>,
    #[cfg(test)]
    pub landings: Vec<(usize, std::ops::Range<usize>)>,
    #[cfg(test)]
    serials: usize,
    /// The most grains it held at once, and how often the ground's snow sank.
    #[cfg(test)]
    pub most_grains: usize,
    #[cfg(test)]
    pub sank: usize,
}

impl Snowfall {
    /// Snow in a box from `origin` (its low corner, on the ground) `cells` across, high and deep,
    /// that takes flakes until it would hold `most` grains not baked, their crystals facing the viewer that
    /// `facing` turns the world to. Beyond the box's sides and below the ground snow cannot go;
    /// above it is open air.
    pub fn new(
        origin: Vec3,
        cells: [usize; 3],
        seed: u64,
        viscosity: Viscosity,
        air: Air,
        most: usize,
        facing: Turn,
    ) -> Snowfall {
        Self::with_split(origin, cells, SPLIT, seed, viscosity, air, most, facing)
    }

    /// As `new`, with `split` steps to a cell: the snow's unit is `SPLIT / split` cells.
    #[allow(clippy::too_many_arguments)]
    pub fn with_split(
        origin: Vec3,
        cells: [usize; 3],
        split: usize,
        seed: u64,
        viscosity: Viscosity,
        air: Air,
        most: usize,
        facing: Turn,
    ) -> Snowfall {
        let scale = split as f32 / SPLIT as f32;
        let size = cells.map(|c| c * split);
        let mut snow = Snowfall {
            origin: origin.map(|v| v * scale),
            scale,
            size,
            cells: vec![EMPTY; size[0] * size[1] * size[2]],
            lowest: vec![u16::MAX; size[0] * size[2]],
            grains: Vec::new(),
            baked: 0,
            baked_on_tree: 0,
            deepest: u16::MAX,
            deep: Vec::new(),
            flakes: Vec::new(),
            awake: Vec::new(),
            ticks: 0,
            landing: None,
            rng: seed,
            viscosity,
            air,
            gusts: [[[0.0; 3]; WAVES]; 2],
            most: most.min((u16::MAX - FIRST_GRAIN) as usize - HEADROOM),
            facing,
            #[cfg(test)]
            gaps: Vec::new(),
            #[cfg(test)]
            landings: Vec::new(),
            #[cfg(test)]
            serials: 0,
            #[cfg(test)]
            most_grains: 0,
            #[cfg(test)]
            sank: 0,
        };
        for axis in 0..2 {
            let shares: Vec<f32> = (0..WAVES).map(|_| 0.3 + snow.random()).collect();
            let total: f32 = shares.iter().sum();
            for (w, share) in shares.into_iter().enumerate() {
                let rate = snow.between(GUST_RATES);
                let phase = snow.random() * std::f32::consts::TAU;
                snow.gusts[axis][w] = [share / total, rate, phase];
            }
        }
        snow
    }

    /// Cells to the snow's unit.
    pub fn unit(&self) -> f32 {
        1.0 / self.scale
    }

    /// A point in cells in the snow's unit, and back.
    fn inward(&self, at: Vec3) -> Vec3 {
        at.map(|v| v * self.scale)
    }

    fn outward(&self, at: Vec3) -> Vec3 {
        at.map(|v| v / self.scale)
    }

    /// A piece as the world draws it, in cells.
    fn shown(&self, p: Piece) -> Piece {
        Piece {
            at: self.outward(p.at),
            size: p.size / self.scale,
            ..p
        }
    }

    /// Lets a flake fall, unless the snow is full. Its place and the square it grows from are in
    /// cells; how fast it falls is in the snow's unit.
    pub fn add(&mut self, flake: Flake) -> bool {
        if self.room() == 0 {
            return false;
        }
        let flake = Flake {
            at: self.inward(flake.at),
            held: flake.held * self.scale,
            ..flake
        };
        let tau = std::f32::consts::TAU;
        let sway = [
            self.between(SWAY_RATES),
            self.random() * tau,
            self.between(SWAY_RATES),
            self.random() * tau,
        ];
        let tumble = Tumble {
            pattern: (self.random() * PATTERNS.len() as f32) as usize % PATTERNS.len(),
            spin: self.between(SPINS) * if self.random() < 0.5 { -1.0 } else { 1.0 },
            turned: self.random() * tau,
            axis: self.random() * std::f32::consts::PI,
            tip: self.between(TIPS),
            rate: self.between(TIP_RATES),
        };
        self.flakes.push(Falling {
            flake,
            at: flake.at,
            was: flake.at,
            velocity: [0.0; 3],
            sway,
            tumble,
            landed: false,
        });
        true
    }

    /// Whether a flake's middle at `at` would touch none of the tree, the ground or the snow; the
    /// box's sides do not count, nor anything beyond them.
    pub fn clear(&self, at: Vec3) -> bool {
        self.clear_by(self.inward(at), REACH)
    }

    /// Whether nothing but the box's sides lies within `reach` of `at` across, up or in depth.
    fn clear_by(&self, at: Vec3, reach: f32) -> bool {
        let span = |a: usize| {
            let lo = ((at[a] - reach - self.origin[a]) / STEP + 1e-3).floor() as i64;
            let hi = ((at[a] + reach - self.origin[a]) / STEP - 1e-3).floor() as i64;
            lo..=hi
        };
        !span(0)
            .any(|i| span(1).any(|j| span(2).any(|k| !matches!(self.get([i, j, k]), EMPTY | WALL))))
    }

    /// The nearest point to `at` that a flake can fall from, within the box's sides.
    pub fn inside(&self, at: Vec3) -> Vec3 {
        let at = self.inward(at);
        self.outward(std::array::from_fn(|a| match a {
            1 => at[1],
            _ => at[a].clamp(
                self.origin[a] + REACH,
                self.origin[a] + self.size[a] as f32 * STEP - REACH,
            ),
        }))
    }

    /// The wind, across and in depth, that a flake with this sway feels `t` seconds in.
    fn wind(&self, t: f32, sway: [f32; 4]) -> [f32; 2] {
        let gust = |axis: usize| -> f32 {
            self.gusts[axis]
                .iter()
                .map(|[share, rate, phase]| share * (rate * t + phase).sin())
                .sum()
        };
        [
            self.air.gust * gust(0) + self.air.sway * (sway[0] * t + sway[1]).sin(),
            self.air.gust * gust(1) + self.air.sway * (sway[2] * t + sway[3]).sin(),
        ]
    }

    /// How many more flakes it takes: as many as its grains, with those of the flakes in the air,
    /// leave room for. Baked snow takes none.
    pub fn room(&self) -> usize {
        let flying = self.flakes.iter().filter(|f| !f.landed).count();
        (self.most.saturating_sub(self.grains.len()) / GRAINS_PER_FLAKE).saturating_sub(flying)
    }

    /// Lets snow on the ground lie as high as the lowest part of the tree over the ground, and no
    /// higher: past that, the heap's bottom melts.
    pub fn keep_off_the_tree(&mut self) {
        let crown = self
            .lowest
            .iter()
            .copied()
            .filter(|&l| l > 0 && l < u16::MAX)
            .min();
        self.deepest = crown.map_or(u16::MAX, |c| c - 1);
    }

    pub fn flake_count(&self) -> usize {
        self.flakes.len()
    }

    /// Seconds since the snow began, at the last tick.
    pub fn seconds(&self) -> f32 {
        self.ticks as f32 * TICK
    }

    /// Makes solid every step whose centre lies within `lo` to `hi` and `inside`. A grain on one
    /// of those steps is pushed up its column to the first free step above, or melts if the box
    /// has none.
    pub fn fill(&mut self, lo: Vec3, hi: Vec3, inside: impl Fn(Vec3) -> bool) {
        let (lo, hi) = (self.inward(lo), self.inward(hi));
        let scale = self.scale;
        let inside = |at: Vec3| inside(at.map(|v| v / scale));
        for at in self.steps(lo, hi).collect::<Vec<_>>() {
            if inside(self.centre(at)) && self.get(at) == BAKED {
                self.unbake(at);
            }
        }
        let mut pushed = Vec::new();
        for at in self.steps(lo, hi) {
            if inside(self.centre(at)) {
                let n = self.index(at);
                if self.cells[n] >= FIRST_GRAIN {
                    pushed.push((self.cells[n] - FIRST_GRAIN) as usize);
                }
                self.cells[n] = SOLID;
                let column = at[2] as usize * self.size[0] + at[0] as usize;
                self.lowest[column] = self.lowest[column].min(at[1] as u16);
            }
        }
        let mut gone = vec![false; self.grains.len()];
        for g in pushed {
            let [i, mut j, k] = self.grains[g].at.map(i64::from);
            while self.get([i, j, k]) != EMPTY {
                j += 1;
            }
            if j >= self.size[1] as i64 {
                gone[g] = true;
                continue;
            }
            let n = self.index([i, j, k]);
            self.cells[n] = FIRST_GRAIN + g as u16;
            let was = self.centre([i, j, k]);
            let grain = &mut self.grains[g];
            grain.at = [i, j, k].map(|v| v as u16);
            grain.going = None;
            grain.part = 0.0;
            grain.speed = 0.0;
            grain.clumped = None;
            grain.was = was;
            self.wake(g);
        }
        self.forget(&gone);
    }

    /// Raises the ground in every column of steps to `top(x, z)` cells over the box's floor at the
    /// column's middle (across and in depth, in cells): its steps there are solid as the ground under
    /// the box is, not a part of the tree. Before any snow lies.
    pub fn raise(&mut self, top: impl Fn(f32, f32) -> f32) {
        for k in 0..self.size[2] {
            for i in 0..self.size[0] {
                let [x, _, z] = self.outward(self.centre([i as i64, 0, k as i64]));
                let high = ((top(x, z) * self.scale / STEP).round() as usize).min(self.size[1]);
                for j in 0..high {
                    let n = self.index([i as i64, j as i64, k as i64]);
                    self.cells[n] = SOLID;
                }
            }
        }
    }

    /// Makes air again every solid step whose centre lies within `lo` to `hi`, as a part of the
    /// world that stood there lies down; the grains on and around it wake to fall or slide into what
    /// opened. The steps stay counted as the lowest solid ones of their columns.
    pub fn open(&mut self, lo: Vec3, hi: Vec3) {
        let (lo, hi) = (self.inward(lo), self.inward(hi));
        let reach = [STEP, STEP, STEP];
        let around: Vec<[i64; 3]> = self
            .steps(
                std::array::from_fn(|a| lo[a] - reach[a]),
                std::array::from_fn(|a| hi[a] + reach[a]),
            )
            .collect();
        for at in self.steps(lo, hi).collect::<Vec<_>>() {
            let n = self.index(at);
            if self.cells[n] == SOLID {
                self.cells[n] = EMPTY;
                self.unbake_faces(at);
            }
        }
        for at in around {
            let near = self.get(at);
            if near >= FIRST_GRAIN {
                self.wake((near - FIRST_GRAIN) as usize);
            }
        }
    }

    /// The steps in the box whose centres lie within `lo` to `hi`.
    fn steps(&self, lo: Vec3, hi: Vec3) -> impl Iterator<Item = [i64; 3]> {
        let first: [i64; 3] =
            std::array::from_fn(|a| ((lo[a] - self.origin[a]) / STEP - 0.5).ceil().max(0.0) as i64);
        let last: [i64; 3] = std::array::from_fn(|a| {
            (((hi[a] - self.origin[a]) / STEP - 0.5).floor() as i64).min(self.size[a] as i64 - 1)
        });
        (first[0]..=last[0]).flat_map(move |i| {
            (first[1]..=last[1]).flat_map(move |j| (first[2]..=last[2]).map(move |k| [i, j, k]))
        })
    }

    /// Lets the oldest grains that lie still with nothing on them melt away until at most `keep`
    /// are left, and forgets the flakes that have landed, so snow can fall without end in a box
    /// that holds only so much.
    pub fn melt(&mut self, keep: usize) {
        self.flakes.retain(|f| !f.landed);
        let Some(mut over) = self.grain_count().checked_sub(keep).filter(|&n| n > 0) else {
            return;
        };
        let mut gone = vec![false; self.grains.len()];
        for (g, grain) in self.grains.iter().enumerate() {
            if over == 0 {
                break;
            }
            let [i, j, k] = grain.at.map(i64::from);
            if !grain.awake && grain.going.is_none() && self.get([i, j + 1, k]) == EMPTY {
                gone[g] = true;
                over -= 1;
            }
        }
        self.forget(&gone);
    }

    /// Takes the grains marked `gone` away, freeing the steps they held.
    fn forget(&mut self, gone: &[bool]) {
        if !gone.contains(&true) {
            return;
        }
        let mut renamed = vec![None; self.grains.len()];
        let mut kept = Vec::with_capacity(self.grains.len());
        let mut freed = Vec::new();
        for (g, grain) in std::mem::take(&mut self.grains).into_iter().enumerate() {
            let at = grain.at.map(i64::from);
            let n = self.index(at);
            if !gone[g] {
                renamed[g] = Some(kept.len());
                self.cells[n] = FIRST_GRAIN + kept.len() as u16;
                kept.push(grain);
            } else if self.cells[n] == FIRST_GRAIN + g as u16 {
                self.cells[n] = EMPTY;
                freed.push(at);
            }
        }
        self.grains = kept;
        self.awake = self.awake.iter().filter_map(|&g| renamed[g]).collect();
        for at in freed {
            self.freed(at);
        }
    }

    /// Whether snow, the tree or the ground lies on every face of a step: not air, nor the box's
    /// sides, past which a face may show.
    fn enclosed(&self, [i, j, k]: [i64; 3]) -> bool {
        FACES
            .iter()
            .all(|d| !matches!(self.get([i + d[0], j + d[1], k + d[2]]), EMPTY | WALL))
    }

    /// Bakes the grains that have lain still `after` ticks enclosed.
    fn bake(&mut self, after: u32) {
        let mut gone = vec![false; self.grains.len()];
        for g in 0..self.grains.len() {
            let grain = self.grains[g];
            let at = grain.at.map(i64::from);
            if !grain.awake
                && grain.going.is_none()
                && self.ticks - grain.since >= after
                && self.enclosed(at)
            {
                gone[g] = true;
                let n = self.index(at);
                self.cells[n] = BAKED;
                self.baked += 1;
                self.baked_on_tree += usize::from(self.on_tree(grain.at));
            }
        }
        self.forget(&gone);
    }

    /// Baked snow at `at` becomes a grain again where it lies, unless there is no id left for it.
    fn unbake(&mut self, at: [i64; 3]) {
        // ponytail: past the last id it stays baked, unseen though a face shows; ids run out only
        // if the snow keeps more than about 61 000 grains unbaked.
        if self.grains.len() >= (u16::MAX - FIRST_GRAIN) as usize {
            return;
        }
        let id = self.grains.len();
        let n = self.index(at);
        self.cells[n] = FIRST_GRAIN + id as u16;
        let at = at.map(|v| v as u16);
        #[cfg(test)]
        let serial = self.serial();
        self.baked -= 1;
        self.baked_on_tree -= usize::from(self.on_tree(at));
        self.grains.push(Grain {
            at,
            going: None,
            part: 0.0,
            speed: 0.0,
            was: self.centre(at.map(i64::from)),
            budget: 0,
            fell: 0,
            awake: false,
            since: self.ticks,
            #[cfg(test)]
            serial,
            clumped: None,
        });
        self.wake(id);
    }

    /// Wakes the baked snow on the faces of a step that opened.
    fn unbake_faces(&mut self, [i, j, k]: [i64; 3]) {
        for d in FACES {
            let at = [i + d[0], j + d[1], k + d[2]];
            if self.get(at) == BAKED {
                self.unbake(at);
            }
        }
    }

    /// A step a grain left: what rested on or beside it may now drop or slide into it, and baked
    /// snow on its faces wakes.
    fn freed(&mut self, from: [i64; 3]) {
        for dj in 0..=1 {
            for di in -1..=1 {
                for dk in -1..=1 {
                    let near = self.get([from[0] + di, from[1] + dj, from[2] + dk]);
                    if near >= FIRST_GRAIN {
                        self.wake((near - FIRST_GRAIN) as usize);
                    }
                }
            }
        }
        self.unbake_faces(from);
    }

    /// Whether snow on this step lies over some part of the tree, not on the ground beside it.
    fn on_tree(&self, at: [u16; 3]) -> bool {
        self.lowest[at[2] as usize * self.size[0] + at[0] as usize] < at[1]
    }

    /// Where still snow stands on something that does not move: the ground, or the top of the tree.
    fn still(&self, at: [i64; 3]) -> bool {
        match self.get(at) {
            BAKED => true,
            v if v >= FIRST_GRAIN => self.grains[(v - FIRST_GRAIN) as usize].going.is_none(),
            _ => false,
        }
    }

    /// The heap of still snow a grain at rest is part of: the step it stands on, the ground or the
    /// tree, and how many steps high it is. None if it stands on snow on its way.
    fn heap(&self, [i, j, k]: [i64; 3]) -> Option<([i64; 3], i64)> {
        let mut base = j;
        while base > 0 && self.still([i, base - 1, k]) {
            base -= 1;
        }
        if base > 0 && self.get([i, base - 1, k]) != SOLID {
            return None;
        }
        let mut top = j + 1;
        while self.still([i, top, k]) {
            top += 1;
        }
        Some(([i, base, k], top - base))
    }

    /// How high a heap standing on `base` may be: on the tree, `PERCHED` steps; on the ground, as
    /// high as the lowest part of the tree stands over the floor.
    fn highest(&self, base: [i64; 3]) -> i64 {
        if self.on_tree(base.map(|v| v as u16)) {
            PERCHED
        } else {
            i64::from(self.deepest)
        }
    }

    /// Marks the heap a grain came to rest on if it stands higher than it may.
    fn measure(&mut self, g: usize) {
        if let Some((base, high)) = self.heap(self.grains[g].at.map(i64::from)) {
            if high > self.highest(base) {
                self.deep.push(base.map(|v| v as u16));
            }
        }
    }

    /// The heaps that stand too high melt at the bottom, the oldest snow, a step a tick: the step
    /// on the ground or the tree goes, and the snow on it sinks a step. Baked snow left with a face
    /// open wakes, as does what rested beside the step its heap left at the top.
    fn sink(&mut self) {
        if self.deep.is_empty() {
            return;
        }
        let mut deep = std::mem::take(&mut self.deep);
        deep.sort();
        deep.dedup();
        let mut gone = vec![false; self.grains.len()];
        let mut sunk = Vec::new();
        for base in deep {
            let [i, b, k] = base.map(i64::from);
            if !self.still([i, b, k]) {
                continue;
            }
            let Some((_, high)) = self.heap([i, b, k]) else {
                continue;
            };
            if high <= self.highest([i, b, k]) {
                continue;
            }
            #[cfg(test)]
            {
                self.sank += 1;
            }
            match self.get([i, b, k]) {
                BAKED => {
                    self.baked -= 1;
                    self.baked_on_tree -= usize::from(self.on_tree(base));
                }
                v => gone[(v - FIRST_GRAIN) as usize] = true,
            }
            for j in b + 1..b + high {
                let v = self.get([i, j, k]);
                let n = self.index([i, j - 1, k]);
                self.cells[n] = v;
                if v >= FIRST_GRAIN {
                    // Drawn on its way down over the next tick.
                    let g = (v - FIRST_GRAIN) as usize;
                    self.grains[g].was = self.centre([i, j, k]);
                    self.grains[g].at[1] -= 1;
                    self.wake(g);
                }
            }
            let n = self.index([i, b + high - 1, k]);
            self.cells[n] = EMPTY;
            sunk.push((base, high - 1));
        }
        self.forget(&gone);
        for &(base, high) in &sunk {
            let [i, b, k] = base.map(i64::from);
            for j in b..b + high {
                if self.get([i, j, k]) == BAKED && !self.enclosed([i, j, k]) {
                    self.unbake([i, j, k]);
                }
            }
            if high > self.highest([i, b, k]) {
                self.deep.push(base);
            }
        }
        for (base, high) in sunk {
            let [i, b, k] = base.map(i64::from);
            self.freed([i, b + high, k]);
        }
    }

    /// The grains it keeps unbaked, and its size in steps across, high and deep.
    #[cfg(test)]
    pub fn unbaked(&self) -> usize {
        self.grains.len()
    }

    #[cfg(test)]
    pub fn steps_in_box(&self) -> [usize; 3] {
        self.size
    }

    /// How high still snow on the ground stands, in steps, and how high it may.
    #[cfg(test)]
    pub fn ground_snow(&self) -> (usize, u16) {
        let mut high = 0;
        for i in 0..self.size[0] {
            for k in 0..self.size[2] {
                // Where the trunk stands there is no ground to lie on.
                if self.lowest[k * self.size[0] + i] == 0 {
                    continue;
                }
                let mut base = 0;
                while self.get([i as i64, base, k as i64]) == SOLID {
                    base += 1;
                }
                let mut j = base;
                while matches!(self.get([i as i64, j, k as i64]), BAKED)
                    || self.get([i as i64, j, k as i64]) >= FIRST_GRAIN
                {
                    j += 1;
                }
                high = high.max((j - base) as usize);
            }
        }
        (high, self.deepest)
    }

    #[cfg(test)]
    fn serial(&mut self) -> usize {
        self.serials += 1;
        self.serials - 1
    }

    /// Every flake has landed, its grains have come apart, and every grain is still.
    pub fn stopped(&self) -> bool {
        self.awake.is_empty()
            && self.flakes.iter().all(|f| f.landed)
            && self.landing.is_none_or(|l| self.ticks >= l + SCATTER)
    }

    /// Runs the ticks up to the `ticks`th; still snow skips them.
    pub fn advance(&mut self, ticks: u32) {
        while self.ticks < ticks {
            if self.stopped() {
                self.ticks = ticks;
                return;
            }
            self.tick();
        }
    }

    /// Runs until the snow stops.
    pub fn settle(&mut self) {
        while !self.stopped() {
            self.tick();
        }
    }

    /// The grains, baked or not.
    pub fn grain_count(&self) -> usize {
        self.grains.len() + self.baked
    }

    /// The grains, `between` (0 to 1) of the way through the last tick: square on their
    /// steps, or, for `SCATTER` ticks after their crystal landed, coming to them from where they
    /// were in it. A grain that falls at once carries its cube down with it as the cube comes to it.
    pub fn grains(&self, between: f32) -> impl Iterator<Item = Piece> + '_ {
        self.grains_here(between).map(|p| self.shown(p))
    }

    fn grains_here(&self, between: f32) -> impl Iterator<Item = Piece> + '_ {
        self.grains.iter().map(move |g| {
            let at = mix3(g.was, self.here(g), between);
            let age = g
                .clumped
                .map_or(0.0, |(_, since)| (self.ticks - since) as f32);
            let p = self.shaped(g, at, age + between);
            // A square grain is on its own step or on its way to a free one: it meets nothing solid.
            if p.size == GRAIN && p.spin == 0.0 && p.tilt == [0.0; 2] {
                p
            } else {
                self.clear_of_solid(p)
            }
        })
    }

    /// A grain as it is drawn with its middle at `at`, `age` ticks after its crystal landed:
    /// squaring up and growing from its cube, reaching each way no farther than it did as a cube or
    /// will as a grain, then square.
    fn shaped(&self, g: &Grain, at: Vec3, age: f32) -> Piece {
        let square = Piece {
            at,
            size: GRAIN,
            spin: 0.0,
            tilt: [0.0; 2],
        };
        let Some((p, _)) = g.clumped else {
            return square;
        };
        let e = smooth(age / SCATTER as f32);
        if e >= 1.0 {
            return square;
        }
        let (spin, tilt) = (p.spin * (1.0 - e), [p.tilt[0], p.tilt[1] * (1.0 - e)]);
        let (was, now) = (turned(p.spin, p.tilt), turned(spin, tilt));
        let size = (0..3)
            .map(|a| (p.size * was[a] + (GRAIN - p.size * was[a]) * e) / now[a])
            .fold(p.size + (GRAIN - p.size) * e, f32::min);
        let at = [0, 1, 2].map(|a| at[a] + p.at[a] * (1.0 - e));
        Piece {
            at,
            size,
            spin,
            tilt,
        }
    }

    /// The deepest a piece's box goes into a step of the tree or the ground, the least across its
    /// three axes.
    fn in_solid(&self, p: &Piece) -> f32 {
        let h = turned(p.spin, p.tilt).map(|t| t * p.size / 2.0);
        let mid = [0, 1, 2].map(|a| ((p.at[a] - self.origin[a]) / STEP).floor() as i64);
        let mut most = 0.0f32;
        for d in 0..27 {
            let at = [0, 1, 2].map(|a| mid[a] + (d / 3i64.pow(a as u32)) % 3 - 1);
            if self.get(at) == SOLID {
                let lo = [0, 1, 2].map(|a| self.origin[a] + at[a] as f32 * STEP);
                let over = (0..3)
                    .map(|a| (p.at[a] + h[a]).min(lo[a] + STEP) - (p.at[a] - h[a]).max(lo[a]));
                most = most.max(over.fold(f32::MAX, f32::min));
            }
        }
        most
    }

    /// A cube on its way to being a grain, pushed out of any step of the tree or the ground its box
    /// would cut into. A cube that rests on an edge while it squares up goes straight to its grain,
    /// and the straight way can clip that edge by a fortieth of a cell; the push grows from nothing
    /// as the box comes to the step.
    fn clear_of_solid(&self, mut p: Piece) -> Piece {
        let h = turned(p.spin, p.tilt).map(|t| t * p.size / 2.0);
        for _ in 0..3 {
            let mid = [0, 1, 2].map(|a| ((p.at[a] - self.origin[a]) / STEP).floor() as i64);
            let mut push: Option<(usize, f32)> = None;
            for d in 0..27 {
                let at = [0, 1, 2].map(|a| mid[a] + (d / 3i64.pow(a as u32)) % 3 - 1);
                if self.get(at) != SOLID {
                    continue;
                }
                let lo = [0, 1, 2].map(|a| self.origin[a] + at[a] as f32 * STEP);
                let over = [0, 1, 2]
                    .map(|a| (p.at[a] + h[a]).min(lo[a] + STEP) - (p.at[a] - h[a]).max(lo[a]));
                if over.iter().any(|&o| o <= 0.0) {
                    continue;
                }
                let a = (0..3).min_by(|&a, &b| over[a].total_cmp(&over[b])).unwrap();
                let by = if p.at[a] < lo[a] + STEP / 2.0 {
                    -over[a]
                } else {
                    over[a]
                };
                if push.is_none_or(|(_, most)| by.abs() > most.abs()) {
                    push = Some((a, by));
                }
            }
            let Some((a, by)) = push else {
                break;
            };
            p.at[a] += by;
        }
        p
    }

    /// Where a grain is: on its step, or part of the way to the next.
    fn here(&self, g: &Grain) -> Vec3 {
        let mut at = self.centre(g.at.map(i64::from));
        if let Some(d) = g.going {
            for a in 0..3 {
                at[a] += d[a] as f32 * STEP * g.part;
            }
        }
        at
    }

    /// The cubes of the crystals that have let go and are still in the air, `between` (0 to 1) of
    /// the way through the last tick, as the grains are: a frame shows the snow a tick late, so
    /// every pose it shows is one the last tick checked.
    pub fn falling(&self, between: f32) -> impl Iterator<Item = Piece> + '_ {
        let now = (self.ticks as f32 - 1.0 + between) * TICK;
        self.flakes
            .iter()
            .filter(|f| !f.landed)
            .flat_map(move |f| self.crystal(f, mix3(f.was, f.at, between), now))
            .map(|p| self.shown(p))
    }

    /// A crystal's cubes as they are drawn `now` around `centre`; none before it lets go. It grows
    /// over `GROW` from the width it let go at to its own, its plate facing the viewer, turning in
    /// its plane and fluttering more as it grows.
    fn crystal(&self, f: &Falling, centre: Vec3, now: f32) -> Vec<Piece> {
        self.crystal_box(f, centre, now).0
    }

    /// A crystal's cubes as `crystal` draws them, and how far each one's turned box reaches from
    /// its middle across, up and in depth.
    fn crystal_box(&self, f: &Falling, centre: Vec3, now: f32) -> (Vec<Piece>, Vec3) {
        let age = now - f.flake.from;
        if age < 0.0 {
            return (Vec::new(), [0.0; 3]);
        }
        let grown = smooth(age / GROW);
        let pitch = STEP * f.flake.size;
        let first = if f.flake.held > 0.0 {
            (f.flake.held / (4.0 * pitch + FLYING)).min(1.0)
        } else {
            SPECK
        };
        let scale = first + (1.0 - first) * grown;
        let t = f.tumble;
        let spin = rotation([0.0, 0.0, 1.0], t.turned + t.spin * age);
        let flutter = rotation(
            [t.axis.cos(), t.axis.sin(), 0.0],
            t.tip * grown * (t.rate * age).sin(),
        );
        let plate = product(transpose(self.facing), product(flutter, spin));
        let (spin, tilt) = square_turn(plate);
        let half = FLYING * scale / 2.0;
        let reach =
            [0, 1, 2].map(|a| half * (plate[a][0].abs() + plate[a][1].abs() + plate[a][2].abs()));
        let cubes = PATTERNS[t.pattern]
            .iter()
            .map(|&[i, j]| {
                let off = apply(
                    plate,
                    [i as f32 * pitch * scale, j as f32 * pitch * scale, 0.0],
                );
                Piece {
                    at: [0, 1, 2].map(|a| centre[a] + off[a]),
                    size: FLYING * scale,
                    spin,
                    tilt,
                }
            })
            .collect();
        (cubes, reach)
    }

    /// Every piece drawn `between` (0 to 1) of the way to the next tick, named so it can be followed
    /// from one tick to the next: the cubes of the crystals in the air, then the grains.
    #[cfg(test)]
    pub fn drawn(&self, between: f32) -> Vec<(Id, Piece)> {
        let now = (self.ticks as f32 + between) * TICK;
        let now = now - TICK;
        let mut out: Vec<(Id, Piece)> = Vec::new();
        for (n, f) in self.flakes.iter().enumerate().filter(|(_, f)| !f.landed) {
            let cubes = self.crystal(f, mix3(f.was, f.at, between), now);
            out.extend(
                cubes
                    .into_iter()
                    .enumerate()
                    .map(|(k, p)| (Id::Cube(n, k), self.shown(p))),
            );
        }
        out.extend(
            self.grains
                .iter()
                .zip(self.grains(between))
                .map(|(g, p)| (Id::Grain(g.serial), p)),
        );
        out
    }

    /// How far a piece reaches into the tree or the ground: of the solid steps its box meets, the
    /// most it overlaps one, the least of its overlaps across, up and in depth.
    #[cfg(test)]
    pub fn sunk(&self, p: &Piece) -> f32 {
        let p = &self.inward_piece(p);
        self.around(p, 1)
            .filter(|&(_, at)| self.get(at) == SOLID)
            .map(|(depth, _)| depth)
            .fold(0.0, f32::max)
            / self.scale
    }

    #[cfg(test)]
    fn inward_piece(&self, p: &Piece) -> Piece {
        Piece {
            at: self.inward(p.at),
            size: p.size * self.scale,
            ..*p
        }
    }

    /// How far a piece's box, in the snow's unit, is from the nearest step that would hold a
    /// crystal up; within three units.
    #[cfg(test)]
    fn gap_here(&self, p: &Piece) -> f32 {
        let h = Self::half(p);
        let mut best = f32::MAX;
        for (_, at) in self
            .around(p, 3 * SPLIT as i64)
            .filter(|&(_, at)| self.holds(at))
        {
            let lo = [0, 1, 2].map(|a| self.origin[a] + at[a] as f32 * STEP);
            let d: f32 = (0..3)
                .map(|a| {
                    (lo[a] - (p.at[a] + h[a]))
                        .max(p.at[a] - h[a] - (lo[a] + STEP))
                        .max(0.0)
                        .powi(2)
                })
                .sum::<f32>()
                .sqrt();
            best = best.min(d);
        }
        best
    }

    /// How far a piece, turned as the shader turns it, reaches each way from its middle.
    #[cfg(test)]
    fn half(p: &Piece) -> Vec3 {
        turned(p.spin, p.tilt).map(|t| t * p.size / 2.0)
    }

    /// The steps within `reach` steps of a piece's middle, each with how far the box that holds the
    /// turned piece overlaps it, the least across its three axes (0 or less where they do not meet).
    #[cfg(test)]
    fn around<'a>(
        &'a self,
        p: &'a Piece,
        reach: i64,
    ) -> impl Iterator<Item = (f32, [i64; 3])> + 'a {
        let h = Self::half(p);
        let mid = [0, 1, 2].map(|a| ((p.at[a] - self.origin[a]) / STEP).floor() as i64);
        (-reach..=reach).flat_map(move |i| {
            (-reach..=reach).flat_map(move |j| {
                (-reach..=reach).map(move |k| {
                    let at = [mid[0] + i, mid[1] + j, mid[2] + k];
                    let depth = (0..3)
                        .map(|a| {
                            let lo = self.origin[a] + at[a] as f32 * STEP;
                            (p.at[a] + h[a]).min(lo + STEP) - (p.at[a] - h[a]).max(lo)
                        })
                        .fold(f32::MAX, f32::min);
                    (depth, at)
                })
            })
        })
    }

    /// The centres of the flakes still in the air.
    #[cfg(test)]
    pub fn in_air(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.flakes
            .iter()
            .filter(|f| !f.landed)
            .map(|f| self.outward(f.at))
    }

    /// How many grains lie on the tree: above some part of it, not on the ground beside it.
    pub fn perched(&self) -> usize {
        self.grains.iter().filter(|g| self.on_tree(g.at)).count() + self.baked_on_tree
    }

    fn tick(&mut self) {
        self.ticks += 1;
        let now = self.ticks as f32 * TICK;
        for f in 0..self.flakes.len() {
            let mut flake = self.flakes[f];
            if flake.landed {
                continue;
            }
            flake.was = flake.at;
            if now >= flake.flake.from {
                if now - TICK < flake.flake.from {
                    flake.at = self.in_front(flake.at);
                    flake.was = flake.at;
                }
                if let Some(next) = self.fall(&mut flake, now) {
                    flake.at = next;
                } else {
                    flake.landed = true;
                    self.land(&flake, now - TICK, f);
                }
            }
            self.flakes[f] = flake;
        }
        let mut order = std::mem::take(&mut self.awake);
        order.sort_by_key(|&g| (self.grains[g].at[1], g));
        for g in order {
            self.grains[g].awake = false;
            self.step(g);
        }
        self.sink();
        if self.ticks.is_multiple_of(SWEEP) {
            self.bake(BAKE_AFTER);
        }
        #[cfg(test)]
        {
            self.most_grains = self.most_grains.max(self.grains.len());
        }
    }

    /// The nearest point to `at` toward the viewer, a tenth of a cell at a time, where a flake is
    /// two steps clear of everything. A flake lets go there: the earlier flakes of a tap can land
    /// on the spot a later one was given before it lets go, and their grains go on a step a tick at
    /// most, so it falls a while, drawn, before it touches; the viewer sees it start where it was put.
    fn in_front(&self, mut at: Vec3) -> Vec3 {
        let eye = self.facing[2];
        while !self.clear_by(at, REACH + 2.0 * STEP) {
            at = [0, 1, 2].map(|a| at[a] + 0.1 * eye[a]);
        }
        at
    }

    /// Where a flake goes in a tick: gravity pulls it down and the air drags it toward the wind and
    /// its own drift, which blow only across and in depth, so it never rises. It goes there only if none of its
    /// cubes, as they will be drawn on the way there and there `now`, would touch anything; else, the wind may not push it
    /// into what is beside it and it falls straight, as far as it can; else it has touched, and
    /// stops where it was.
    fn fall(&self, flake: &mut Falling, now: f32) -> Option<Vec3> {
        let [wx, wz] = self.wind(now, flake.sway);
        let [wx, wz] = [wx + flake.flake.drift[0], wz + flake.flake.drift[1]];
        let drag = self.air.gravity / flake.flake.terminal;
        let v = &mut flake.velocity;
        v[0] += drag * (wx - v[0]) * TICK;
        v[1] += (-self.air.gravity - drag * v[1]) * TICK;
        v[2] += drag * (wz - v[2]) * TICK;
        for c in v.iter_mut() {
            *c = c.clamp(-FASTEST / TICK, FASTEST / TICK);
        }
        let mut next = [0, 1, 2].map(|i| flake.at[i] + flake.velocity[i] * TICK);
        for a in [0, 2] {
            let (lo, hi) = (
                self.origin[a] + REACH,
                self.origin[a] + self.size[a] as f32 * STEP - REACH,
            );
            if !(lo..=hi).contains(&next[a]) {
                next[a] = next[a].clamp(lo, hi);
                flake.velocity[a] = 0.0;
            }
        }
        // It is drawn on its way, half a tick in as well as at the end.
        let free = |to: Vec3| {
            !self.touches(flake, to, now)
                && !self.touches(flake, mix3(flake.at, to, 0.5), now - TICK / 2.0)
        };
        if free(next) {
            return Some(next);
        }
        // Straight down, or as far down as it can come this tick, slowing to touch.
        for share in [1.0, 0.5, 0.25, 0.125] {
            let down = [
                flake.at[0],
                flake.at[1] + (next[1] - flake.at[1]) * share,
                flake.at[2],
            ];
            if free(down) {
                flake.velocity = [0.0, flake.velocity[1] * share, 0.0];
                return Some(down);
            }
        }
        None
    }

    /// Whether any of a flake's cubes, drawn around `centre` at `now`, would meet a step that holds
    /// it up. The box's sides do not count; its middle stays `REACH` inside them.
    fn touches(&self, flake: &Falling, centre: Vec3, now: f32) -> bool {
        let (cubes, reach) = self.crystal_box(flake, centre, now);
        let step = |a: usize, v: f32| ((v - self.origin[a]) / STEP).floor() as i64;
        cubes.iter().any(|c| {
            let span =
                |a: usize| step(a, c.at[a] - reach[a] + 1e-4)..=step(a, c.at[a] + reach[a] - 1e-4);
            span(0).any(|i| span(1).any(|j| span(2).any(|k| self.holds([i, j, k]))))
        })
    }

    /// Whether a step holds up a crystal that comes to it: the tree and the ground do, and so does
    /// a grain at rest on something still. A grain on its way, or on one that is, holds nothing up.
    fn holds(&self, [i, j, k]: [i64; 3]) -> bool {
        let still = |at: [i64; 3]| match self.get(at) {
            EMPTY | WALL => false,
            SOLID | BAKED => true,
            g => self.grains[(g - FIRST_GRAIN) as usize].going.is_none(),
        };
        still([i, j, k]) && (self.get([i, j, k]) == SOLID || still([i, j - 1, k]))
    }

    /// A crystal that touched breaks into its cubes as it was drawn `when`, the tick before, each a
    /// grain on the step its middle is in, or if another of its cubes has that the nearest free one.
    /// Each grain starts from where it was in the crystal.
    fn land(&mut self, flake: &Falling, when: f32, #[allow(unused_variables)] n: usize) {
        let mut pieces = self.crystal(flake, flake.at, when.max(flake.flake.from));
        #[cfg(test)]
        self.gaps.push(
            pieces
                .iter()
                .map(|p| self.gap_here(p))
                .fold(f32::MAX, f32::min)
                / self.scale,
        );
        pieces.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
        #[cfg(test)]
        let first = self.serials;
        for piece in pieces {
            self.add_grain(piece);
        }
        #[cfg(test)]
        self.landings.push((n, first..self.serials));
        self.landing = Some(self.ticks);
    }

    /// A new grain where a cube was: on the step the cube's middle is in, or the free step nearest
    /// it, the lower of two as near, within two cells.
    fn add_grain(&mut self, cube: Piece) {
        let inside = |p: [i64; 3]| (0..3).all(|a| p[a] >= 0 && p[a] < self.size[a] as i64);
        let own = [0, 1, 2].map(|a| {
            (((cube.at[a] - self.origin[a]) / STEP).floor() as i64)
                .clamp(0, self.size[a] as i64 - 1)
        });
        let reach = 2 * SPLIT as i64;
        let far = |p: &[i64; 3]| {
            (0..3)
                .map(|a| (self.centre(*p)[a] - cube.at[a]).powi(2))
                .sum::<f32>()
        };
        let at = if self.get(own) == EMPTY {
            own
        } else {
            (-reach..=reach)
                .flat_map(|i| {
                    (-reach..=reach).flat_map(move |j| (-reach..=reach).map(move |k| [i, j, k]))
                })
                .map(|d| [own[0] + d[0], own[1] + d[1], own[2] + d[2]])
                .filter(|&p| inside(p) && self.get(p) == EMPTY)
                .min_by(|p, q| far(p).total_cmp(&far(q)).then(p[1].cmp(&q[1])))
                .expect("room for a crystal's grains near where it touched")
        };
        let id = self.grains.len();
        #[cfg(test)]
        let serial = self.serial();
        self.grains.push(Grain {
            at: at.map(|v| v as u16),
            going: None,
            part: 0.0,
            speed: 0.0,
            was: self.centre(at),
            budget: 0,
            fell: FRESH_FALL,
            awake: false,
            since: self.ticks,
            #[cfg(test)]
            serial,
            clumped: Some((
                Piece {
                    at: [0, 1, 2].map(|a| cube.at[a] - self.centre(at)[a]),
                    ..cube
                },
                self.ticks,
            )),
        });
        let n = self.index(at);
        self.cells[n] = FIRST_GRAIN + id as u16;
        self.wake(id);
    }

    /// A grain's tick. On its way to a step, it goes on, speeding up if it falls, and gets there
    /// when it has come all the way; behind a grain falling out of that step it follows; if snow
    /// came to rest there first, it draws back to its own. On its step with nothing under it, or a
    /// grain falling out of the step under it, it starts to fall from rest. Else it has come to
    /// rest: one that fell far enough may slide a few times, now and then, down beside what it
    /// rests on, and one that landed against the tree or the ground seldom does.
    fn step(&mut self, g: usize) {
        let grain = self.grains[g];
        self.grains[g].was = self.here(&grain);
        let [i, j, k] = grain.at.map(i64::from);
        let Some(d) = grain.going else {
            if self.space([i, j - 1, k]).is_some() {
                self.grains[g].going = Some(DOWN);
                self.grains[g].speed = 0.0;
                return self.go(g);
            }
            self.rest(g);
            if self.grains[g].going.is_none() {
                self.measure(g);
            }
            return;
        };
        let to = [i + d[0] as i64, j + d[1] as i64, k + d[2] as i64];
        // Behind a grain that fell into that step after it set out and is not as far on, it draws
        // back as from one that came to rest there.
        let behind = self.space(to).is_some_and(|(far, _)| far >= grain.part);
        if self.get(to) == EMPTY || d == DOWN && behind {
            return self.go(g);
        }
        let back = grain.part - SLIDE * TICK / (STEP * length(d));
        self.grains[g].part = back.max(0.0);
        if back <= 0.0 {
            self.grains[g].going = None;
            self.grains[g].speed = 0.0;
        }
        self.wake(g);
    }

    /// A grain goes a tick's way toward the step it is going to, and onto it if it gets there; a
    /// falling one with nothing under that step falls on, the rest of its way into the next.
    fn go(&mut self, g: usize) {
        let grain = self.grains[g];
        let d = grain.going.unwrap_or(DOWN);
        let falling = d == DOWN;
        let [i, j, k] = grain.at.map(i64::from);
        let to = [i + d[0] as i64, j + d[1] as i64, k + d[2] as i64];
        let mut speed = if falling {
            (grain.speed + self.air.gravity * TICK).min(GRAIN_TERMINAL)
        } else {
            SLIDE
        };
        let mut part = grain.part + speed * TICK / (STEP * length(d));
        if let Some((behind, pace)) = self.space(to).filter(|_| falling) {
            if part > behind {
                part = behind;
                speed = speed.min(pace);
            }
        }
        if self.catches(&grain, d, part) {
            self.grains[g].speed = 0.0;
            return self.wake(g);
        }
        self.grains[g].speed = speed;
        self.grains[g].part = part.min(1.0);
        self.wake(g);
        if part < 1.0 {
            return;
        }
        self.move_grain(g, to);
        if falling {
            self.grains[g].fell = self.grains[g].fell.saturating_add(1);
        }
        let on = self.space([to[0], to[1] - 1, to[2]]).filter(|_| falling);
        if let Some((behind, pace)) = on {
            self.grains[g].going = Some(DOWN);
            self.grains[g].part = (part - 1.0).min(behind);
            if part - 1.0 > behind {
                self.grains[g].speed = speed.min(pace);
            }
        } else {
            self.grains[g].going = None;
            self.grains[g].part = 0.0;
            self.grains[g].speed = 0.0;
        }
    }

    /// Whether a grain still squaring up from its cube would, going `part` of the way along `d`
    /// this tick, carry the cube into the tree or the ground beside its own column: then the cube
    /// rests on that edge until it is square enough to pass.
    fn catches(&self, grain: &Grain, d: [i8; 3], part: f32) -> bool {
        let Some((_, since)) = grain.clumped else {
            return false;
        };
        let age = (self.ticks - since) as f32;
        if age >= SCATTER as f32 {
            return false;
        }
        let c = self.centre(grain.at.map(i64::from));
        let at = [0, 1, 2].map(|a| c[a] + f32::from(d[a]) * STEP * part.min(1.0));
        [0.5, 1.0]
            .iter()
            .any(|&b| self.in_solid(&self.shaped(grain, mix3(grain.was, at, b), age + b)) > 1e-3)
    }

    /// How far a grain above may come down into a step, and how fast: all the way if it is empty,
    /// or right behind a grain falling out of it, as far as that one has gone; none otherwise.
    fn space(&self, at: [i64; 3]) -> Option<(f32, f32)> {
        match self.get(at) {
            EMPTY => Some((1.0, f32::MAX)),
            SOLID | WALL | BAKED => None,
            n => {
                let below = self.grains[(n - FIRST_GRAIN) as usize];
                (below.going == Some(DOWN)).then_some((below.part, below.speed))
            }
        }
    }

    /// A grain on its step with something under it.
    fn rest(&mut self, g: usize) {
        let grain = self.grains[g];
        let [i, j, k] = grain.at.map(i64::from);
        if grain.fell > 0 {
            let fresh = grain.fell >= FRESH_FALL;
            self.grains[g].fell = 0;
            if fresh {
                self.grains[g].budget = self.viscosity.budget;
            }
            let against = [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
                .iter()
                .any(|d| self.get([i + d[0], j + d[1], k + d[2]]) == SOLID);
            if against && self.random() < self.viscosity.cling {
                self.grains[g].budget = 0;
            }
        }
        if self.grains[g].budget == 0 {
            return;
        }
        let mut ways = [[0i8; 3]; 8];
        let mut n = 0;
        for di in -1..=1 {
            for dk in -1..=1 {
                if (di, dk) != (0, 0)
                    && self.get([i + di, j, k + dk]) == EMPTY
                    && self.get([i + di, j - 1, k + dk]) == EMPTY
                    && self.get([i + di, j, k]) == EMPTY
                    && self.get([i, j, k + dk]) == EMPTY
                {
                    ways[n] = [di as i8, 0, dk as i8];
                    n += 1;
                }
            }
        }
        if n == 0 {
            return;
        }
        if self.random() < self.viscosity.slide {
            // Over the edge first, then down, and only past open sides: a grain never cuts a corner.
            self.grains[g].going = Some(ways[(self.random() * n as f32) as usize % n]);
            self.grains[g].part = 0.0;
            self.grains[g].budget -= 1;
            self.go(g);
        } else {
            self.wake(g);
        }
    }

    fn move_grain(&mut self, g: usize, to: [i64; 3]) {
        let from = self.grains[g].at.map(i64::from);
        let n = self.index(from);
        self.cells[n] = EMPTY;
        let n = self.index(to);
        self.cells[n] = FIRST_GRAIN + g as u16;
        self.grains[g].at = to.map(|v| v as u16);
        self.wake(g);
        self.freed(from);
    }

    fn wake(&mut self, g: usize) {
        self.grains[g].since = self.ticks;
        if !self.grains[g].awake {
            self.grains[g].awake = true;
            self.awake.push(g);
        }
    }

    /// What is at a step: below the ground is solid, beyond the sides a wall, above the box air.
    fn get(&self, [i, j, k]: [i64; 3]) -> u16 {
        if j >= self.size[1] as i64 {
            EMPTY
        } else if j < 0 {
            SOLID
        } else if i < 0 || k < 0 || i >= self.size[0] as i64 || k >= self.size[2] as i64 {
            WALL
        } else {
            self.cells[self.index([i, j, k])]
        }
    }

    fn index(&self, [i, j, k]: [i64; 3]) -> usize {
        (j as usize * self.size[2] + k as usize) * self.size[0] + i as usize
    }

    fn centre(&self, at: [i64; 3]) -> Vec3 {
        [0, 1, 2].map(|a| self.origin[a] + (at[a] as f32 + 0.5) * STEP)
    }

    fn between(&mut self, (lo, hi): (f32, f32)) -> f32 {
        lo + (hi - lo) * self.random()
    }

    fn random(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A turn by `angle` radians about the unit `axis`.
fn rotation(axis: Vec3, angle: f32) -> Turn {
    let (s, c) = angle.sin_cos();
    let [x, y, z] = axis;
    let k = [[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]];
    std::array::from_fn(|r| {
        std::array::from_fn(|q| c * f32::from(r == q) + (1.0 - c) * axis[r] * axis[q] + s * k[r][q])
    })
}

fn product(a: Turn, b: Turn) -> Turn {
    std::array::from_fn(|r| std::array::from_fn(|q| (0..3).map(|k| a[r][k] * b[k][q]).sum()))
}

fn transpose(m: Turn) -> Turn {
    std::array::from_fn(|r| std::array::from_fn(|q| m[q][r]))
}

fn apply(m: Turn, v: Vec3) -> Vec3 {
    std::array::from_fn(|r| (0..3).map(|k| m[r][k] * v[k]).sum())
}

/// How the shader turns a cube to look as `m` turns it: a cube looks the same turned any of the 24
/// ways that take its faces to faces, so of those the one nearest no turn at all, as a turn about
/// the vertical and then a tip about a level axis.
fn square_turn(m: Turn) -> (f32, [f32; 2]) {
    let mut best = (f32::MIN, m);
    for p in [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [0, 2, 1],
        [2, 1, 0],
        [1, 0, 2],
    ] {
        let odd = p[0] == 0 && p[1] == 2 || p[0] == 2 && p[1] == 1 || p[0] == 1 && p[1] == 0;
        for signs in 0..8 {
            let sign = |r: usize| if signs >> r & 1 == 1 { -1.0 } else { 1.0 };
            if (sign(0) * sign(1) * sign(2) < 0.0) != odd {
                continue;
            }
            let s: Turn = std::array::from_fn(|r| {
                std::array::from_fn(|q| if p[r] == q { sign(r) } else { 0.0 })
            });
            let turned = product(m, s);
            let trace = turned[0][0] + turned[1][1] + turned[2][2];
            if trace > best.0 {
                best = (trace, turned);
            }
        }
    }
    let m = best.1;
    // The tip takes the vertical to where `m` does, about the level axis square to both.
    let up = [m[0][1], m[1][1], m[2][1]];
    let lean = (up[0] * up[0] + up[2] * up[2]).sqrt();
    let tip = lean.atan2(up[1]);
    let axis = if lean > 1e-6 {
        (-up[0]).atan2(up[2])
    } else {
        0.0
    };
    let across = apply(
        rotation([axis.cos(), 0.0, axis.sin()], -tip),
        [m[0][0], m[1][0], m[2][0]],
    );
    ((-across[2]).atan2(across[0]), [axis, tip])
}

/// How far a cube of unit size, turned as the shader turns it, reaches across, up and in depth.
fn turned(spin: f32, tilt: [f32; 2]) -> Vec3 {
    let axes = [0, 1, 2]
        .map(|k| crate::view::turning(spin, tilt, std::array::from_fn(|a| f32::from(a == k))));
    [0, 1, 2].map(|a| axes.iter().map(|v| v[a].abs()).sum())
}

/// How far a move of one step each way along `d` goes, in steps.
fn length(d: [i8; 3]) -> f32 {
    d.iter().map(|&v| f32::from(v * v)).sum::<f32>().sqrt()
}

fn mix3(a: Vec3, b: Vec3, e: f32) -> Vec3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * e)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::turning;

    const SAND: Viscosity = Viscosity {
        slide: 1.0,
        budget: u8::MAX,
        cling: 0.0,
    };
    const CALM: Air = Air {
        gust: 0.0,
        sway: 0.0,
        ..AIR
    };

    const LEVEL: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn flake(at: Vec3, from: f32, terminal: f32) -> Flake {
        Flake {
            at,
            from,
            terminal,
            held: 0.0,
            size: 1.0,
            drift: [0.0; 2],
        }
    }

    /// Snow in a box `cells` across, high and deep, centred across and in depth on the origin.
    fn open(
        cells: [usize; 3],
        flakes: Vec<Flake>,
        seed: u64,
        viscosity: Viscosity,
        air: Air,
    ) -> Snowfall {
        let half = [cells[0] as f32 / 2.0, 0.0, cells[2] as f32 / 2.0];
        let mut snow = Snowfall::new(
            half.map(|v| -v),
            cells,
            seed,
            viscosity,
            air,
            usize::MAX,
            LEVEL,
        );
        for f in flakes {
            assert!(snow.add(f));
        }
        snow
    }

    /// A 20 x 30 x 20 box, a platform 4 cells square and 1 high standing 10 cells up in its middle.
    fn ledge(flakes: Vec<Flake>, seed: u64, viscosity: Viscosity) -> Snowfall {
        let mut snow = open([20, 30, 20], flakes, seed, viscosity, AIR);
        snow.fill([-2.0, 10.0, -2.0], [2.0, 11.0, 2.0], |_| true);
        snow
    }

    fn shower(count: usize, spread: f32, seed: u64) -> Vec<Flake> {
        let mut rng = Snowfall::new([0.0; 3], [1, 1, 1], seed, SNOW, AIR, 0, LEVEL);
        (0..count)
            .map(|n| {
                let at = [
                    (rng.random() * 2.0 - 1.0) * spread,
                    28.0,
                    (rng.random() * 2.0 - 1.0) * spread,
                ];
                flake(at, n as f32 * 0.05, 4.0 + rng.random() * 3.0)
            })
            .collect()
    }

    /// Where the grains lie, then the baked snow.
    fn cells(snow: &Snowfall) -> Vec<[u16; 3]> {
        let mut baked = Vec::new();
        for j in 0..snow.size[1] {
            for k in 0..snow.size[2] {
                for i in 0..snow.size[0] {
                    let at = [i, j, k].map(|v| v as u16);
                    if snow.get(at.map(i64::from)) == BAKED {
                        baked.push(at);
                    }
                }
            }
        }
        snow.grains.iter().map(|g| g.at).chain(baked).collect()
    }

    #[test]
    fn every_flake_becomes_its_grains_and_none_is_lost_or_inside_the_tree() {
        let mut snow = ledge(shower(60, 6.0, 1), 7, SNOW);
        for t in (0..3000).step_by(10) {
            snow.advance(t);
            let landed = snow.flakes.iter().filter(|f| f.landed).count();
            assert_eq!(snow.grain_count(), landed * GRAINS_PER_FLAKE);
        }
        assert!(snow.stopped());
        assert_eq!(snow.grain_count(), 60 * GRAINS_PER_FLAKE);
        let mut seen = std::collections::HashSet::new();
        for (g, at) in cells(&snow).into_iter().enumerate() {
            assert!(seen.insert(at), "two grains at {at:?}");
            let at = at.map(i64::from);
            let id = FIRST_GRAIN as usize + g;
            assert_eq!(
                snow.get(at),
                if g < snow.grains.len() {
                    id as u16
                } else {
                    BAKED
                }
            );
            assert!(
                snow.get([at[0], at[1] - 1, at[2]]) != EMPTY,
                "{at:?} rests on something"
            );
        }
    }

    /// Whether every baked step is still covered on every face.
    fn baked_stay_covered(snow: &Snowfall) -> bool {
        cells(snow)[snow.grains.len()..]
            .iter()
            .all(|at| snow.enclosed(at.map(i64::from)))
    }

    #[test]
    fn baked_snow_stops_a_flake_where_the_same_snow_unbaked_does() {
        let mut snow = ledge(shower(150, 2.5, 4), 5, SNOW);
        snow.settle();
        let mut baked = snow.clone();
        baked.bake(0);
        assert!(baked.baked > 100, "{} baked", baked.baked);
        assert_eq!(baked.grain_count(), snow.grain_count());
        assert_eq!(baked.perched(), snow.perched());
        assert!(baked_stay_covered(&baked));
        // The same flake on each, the unbaked snow kept from baking as it falls.
        let landing = |mut s: Snowfall, keep: bool| {
            let first = s.serials;
            assert!(s.add(flake([0.3, 24.0, -0.2], s.seconds(), 5.0)));
            while s.serials == first {
                if keep {
                    let now = s.ticks;
                    s.grains.iter_mut().for_each(|g| g.since = now);
                }
                s.tick();
            }
            let mut at: Vec<[u16; 3]> = s
                .grains
                .iter()
                .filter(|g| g.serial >= first)
                .map(|g| g.at)
                .collect();
            at.sort();
            (s.ticks, at)
        };
        let (when, at) = landing(snow, true);
        assert_eq!(at.len(), GRAINS_PER_FLAKE);
        assert_eq!(
            landing(baked, false),
            (when, at),
            "it lands on the same tick, on the same steps"
        );
    }

    #[test]
    fn baked_snow_wakes_where_it_lies_as_soon_as_a_face_opens() {
        let mut snow = ledge(shower(150, 2.5, 4), 5, SNOW);
        snow.settle();
        snow.bake(0);
        let total = snow.grain_count();
        // A baked step with a grain on one face: that grain melts.
        let baked = cells(&snow)[snow.grains.len()..].to_vec();
        let (at, g) = baked
            .iter()
            .find_map(|at| {
                let [i, j, k] = at.map(i64::from);
                FACES.iter().find_map(|d| {
                    let v = snow.get([i + d[0], j + d[1], k + d[2]]);
                    (v >= FIRST_GRAIN).then(|| (*at, (v - FIRST_GRAIN) as usize))
                })
            })
            .expect("a baked step beside a grain");
        let mut gone = vec![false; snow.grains.len()];
        gone[g] = true;
        snow.forget(&gone);
        let v = snow.get(at.map(i64::from));
        assert!(v >= FIRST_GRAIN, "a grain again");
        assert_eq!(
            snow.grains[(v - FIRST_GRAIN) as usize].at,
            at,
            "where it lay"
        );
        assert_eq!(snow.grain_count(), total - 1);
        // The ledge lies down under it all: what wakes falls, and none is lost or left uncovered.
        snow.open([-2.0, 10.0, -2.0], [2.0, 11.0, 2.0]);
        snow.settle();
        assert_eq!(snow.grain_count(), total - 1);
        assert!(baked_stay_covered(&snow));
        assert!(cells(&snow).iter().all(|a| a[1] < 50), "it fell");
    }

    #[test]
    fn it_stops_and_draws_nothing_more() {
        let mut snow = ledge(shower(200, 9.0, 2), 3, SNOW);
        snow.advance(3000);
        assert!(snow.stopped(), "still moving after 100 s");
        let at = cells(&snow);
        snow.advance(3100);
        assert_eq!(cells(&snow), at);
        assert_eq!(snow.falling(1.0).count(), 0);
    }

    #[test]
    fn the_same_seed_gives_the_same_snow() {
        let run = |seed| {
            let mut snow = ledge(shower(40, 5.0, 4), seed, SNOW);
            snow.settle();
            cells(&snow)
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }

    #[test]
    fn snow_lies_on_the_ledge_and_spills_to_the_ground() {
        let mut snow = ledge(shower(80, 4.0, 5), 1, SNOW);
        snow.settle();
        let on = snow.perched();
        assert!(on > 0, "some snow stays on the ledge");
        assert!(on < snow.grain_count(), "some reaches the ground");
        let ground = cells(&snow).iter().filter(|a| a[1] == 0).count();
        assert!(ground > 0);
    }

    /// Flakes dropped one after another on the same spot of open ground, in still air.
    fn heap(viscosity: Viscosity, seed: u64) -> (u16, f32) {
        let flakes = (0..40)
            .map(|n| flake([0.0, 28.0, 0.0], n as f32 * 0.3, 6.0))
            .collect();
        let mut snow = open([20, 30, 20], flakes, seed, viscosity, CALM);
        snow.settle();
        let at = cells(&snow);
        let high = at.iter().map(|a| a[1]).max().unwrap();
        let mid = (snow.size[0] / 2) as f32;
        let wide = at
            .iter()
            .map(|a| ((a[0] as f32 + 0.5 - mid).powi(2) + (a[2] as f32 + 0.5 - mid).powi(2)).sqrt())
            .sum::<f32>()
            / at.len() as f32;
        (high, wide)
    }

    #[test]
    fn snow_heaps_higher_and_spreads_less_than_sand() {
        for seed in [1, 2, 3] {
            let (snow_high, snow_wide) = heap(SNOW, seed);
            let (sand_high, sand_wide) = heap(SAND, seed);
            assert!(snow_high > sand_high, "{snow_high} vs sand {sand_high}");
            assert!(snow_wide < sand_wide, "{snow_wide} vs sand {sand_wide}");
        }
    }

    #[test]
    fn snow_by_the_side_of_the_box_heaps_rather_than_climbs_it() {
        let flakes = (0..40)
            .map(|n| flake([-9.5, 28.0, 0.0], n as f32 * 0.3, 6.0))
            .collect();
        let mut snow = open([20, 30, 20], flakes, 1, SNOW, CALM);
        snow.settle();
        let high = cells(&snow).iter().map(|a| a[1]).max().unwrap();
        // Half a heap against the wall stands a little higher than a whole one in the open.
        let (open_high, _) = heap(SNOW, 1);
        assert!(
            high <= open_high + open_high / 2 + 1,
            "{high} steps high against {open_high} in the open"
        );
    }

    #[test]
    fn a_landing_crystal_s_grains_go_on_from_where_its_cubes_were() {
        let mut snow = open(
            [10, 12, 10],
            vec![flake([0.0, 8.0, 0.0], 0.0, 4.0)],
            3,
            SNOW,
            AIR,
        );
        let mut tick = 0;
        let order = |mut v: Vec<Piece>| {
            v.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap());
            v
        };
        while snow.grain_count() == 0 {
            let before: Vec<Piece> = snow.falling(1.0).collect();
            tick += 1;
            snow.advance(tick);
            if snow.grain_count() > 0 {
                let after: Vec<Piece> = snow.grains(0.0).collect();
                // The same up to float rounding: the landing tick's time is its own sum.
                let close = |a: &Piece, b: &Piece| {
                    let near = |x: f32, y: f32| (x - y).abs() < 1e-5;
                    (0..3).all(|i| near(a.at[i], b.at[i]))
                        && near(a.size, b.size)
                        && near(a.spin, b.spin)
                        && (0..2).all(|i| near(a.tilt[i], b.tilt[i]))
                };
                let (before, after) = (order(before.clone()), order(after));
                assert!(
                    before.len() == after.len() && before.iter().zip(&after).all(|(a, b)| close(a, b)),
                    "the frame before it lands and the one after draw the same:\n{before:?}\n{after:?}"
                );
                assert!(
                    before.iter().any(|p| p.spin != 0.0 || p.tilt[1] != 0.0),
                    "it was turning"
                );
            }
        }
        // They come apart to their steps and lie square, each moving a little a frame.
        let mut was: Vec<Piece> = snow.grains(0.0).collect();
        for k in 1..=4 * SCATTER {
            let now: Vec<Piece> = snow.grains((k % 4) as f32 / 4.0).collect();
            for (a, b) in was.iter().zip(&now) {
                let moved = (0..3)
                    .map(|i| (a.at[i] - b.at[i]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                assert!(moved < 0.5 * STEP, "{moved} in a quarter tick");
            }
            was = now;
            if k % 4 == 3 {
                tick += 1;
                snow.advance(tick);
            }
        }
        snow.settle();
        assert!(snow
            .grains(0.0)
            .all(|p| p.size == GRAIN && p.spin == 0.0 && p.tilt[1] == 0.0));
    }

    #[test]
    fn a_falling_crystal_keeps_its_pattern_as_it_grows_turns_and_flutters() {
        let flakes = (0..12)
            .map(|n| flake([n as f32 * 2.0 - 11.0, 28.0, 0.0], 0.0, 4.0))
            .collect();
        let mut snow = open([30, 30, 10], flakes, 5, SNOW, AIR);
        let mut later = snow.clone();
        later.flakes[0].flake.from = 0.5;
        later.advance(14);
        assert_eq!(
            later.falling(0.9).count(),
            11 * GRAINS_PER_FLAKE,
            "nothing shows before it lets go"
        );
        let patterns: std::collections::HashSet<usize> =
            snow.flakes.iter().map(|f| f.tumble.pattern).collect();
        assert!(patterns.len() >= 2, "the patterns mix: {patterns:?}");
        let mut faced = Vec::new();
        for tick in 1..60 {
            snow.advance(tick);
            let f = snow.flakes[0];
            let pieces = snow.crystal(&f, f.at, tick as f32 * TICK);
            assert_eq!(pieces.len(), GRAINS_PER_FLAKE);
            let scale = pieces[0].size / FLYING;
            let grown = tick as f32 * TICK >= GROW;
            assert!(
                (SPECK - 1e-4..=1.0 + 1e-4).contains(&scale) && (scale > 0.999) == grown,
                "{scale} at {tick}"
            );
            // Rigid: each cube stays its pattern's distance from the middle one, scaled.
            let mid = pieces[PATTERNS[f.tumble.pattern]
                .iter()
                .position(|&p| p == [0, 0])
                .unwrap()]
            .at;
            for (p, &[i, j]) in pieces.iter().zip(&PATTERNS[f.tumble.pattern]) {
                let d = (0..3)
                    .map(|a| (p.at[a] - mid[a]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                let want = STEP * scale * ((i * i + j * j) as f32).sqrt();
                assert!((d - want).abs() < 1e-3, "{d} against {want}");
            }
            // Its plate faces the viewer, give or take its flutter: the cubes' depths spread less than
            // their reach across and up.
            let (lo, hi) = pieces.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p.at[2]), hi.max(p.at[2]))
            });
            faced.push((hi - lo) / (4.0 * STEP * scale));
        }
        assert!(
            faced
                .iter()
                .all(|&d| d < 2f32.sqrt() * (TIPS.1 + 0.05).sin()),
            "{faced:?}"
        );
        assert!(
            faced.iter().cloned().fold(0.0, f32::max) > 0.1,
            "it flutters out of its plane"
        );
        let angle = |n: usize| {
            let f = snow.flakes[0];
            let p = snow.crystal(&f, f.at, n as f32 * TICK);
            (p[0].at[1] - p[12].at[1]).atan2(p[0].at[0] - p[12].at[0])
        };
        assert!((angle(40) - angle(20)).abs() > 0.2, "it turns in its plane");
    }

    #[test]
    fn a_cube_is_drawn_turned_the_least_way_that_looks_the_same() {
        let mut rng = Snowfall::new([0.0; 3], [1, 1, 1], 4, SNOW, AIR, 0, LEVEL);
        for _ in 0..200 {
            let axis = [rng.random() - 0.5, rng.random() - 0.5, rng.random() - 0.5];
            let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
            let m = rotation(axis.map(|v| v / n), rng.random() * std::f32::consts::TAU);
            let (spin, tilt) = square_turn(m);
            let drawn: Turn = transpose(
                [0, 1, 2].map(|q| turning(spin, tilt, std::array::from_fn(|k| f32::from(k == q)))),
            );
            // What the shader draws differs from `m` only by a turn that takes the cube's faces to faces.
            let between = product(transpose(m), drawn);
            for row in between {
                for v in row {
                    assert!(
                        v.abs() < 1e-3 || (v.abs() - 1.0).abs() < 1e-3,
                        "{between:?}"
                    );
                }
            }
            let trace = drawn[0][0] + drawn[1][1] + drawn[2][2];
            assert!(
                ((trace - 1.0) / 2.0).acos() < 63f32.to_radians(),
                "turned {trace}"
            );
        }
    }

    #[test]
    fn it_takes_flakes_until_it_is_full() {
        let at = [0.0, 8.0, 0.0];
        let mut snow = Snowfall::new(
            [-5.0, 0.0, -5.0],
            [10, 10, 10],
            1,
            SNOW,
            CALM,
            3 * GRAINS_PER_FLAKE + 5,
            LEVEL,
        );
        assert!(snow.add(flake(at, 0.0, 5.0)) && snow.add(flake(at, 0.5, 5.0)));
        snow.settle();
        assert_eq!(snow.grain_count(), 2 * GRAINS_PER_FLAKE);
        // Snow that has stopped moves again for a flake that comes later, then stops again.
        assert!(snow.add(flake(at, snow.ticks as f32 * TICK, 5.0)));
        assert!(!snow.stopped());
        assert!(!snow.add(flake(at, snow.ticks as f32 * TICK, 5.0)), "full");
        assert_eq!(snow.room(), 0);
        snow.settle();
        assert_eq!(snow.grain_count(), 3 * GRAINS_PER_FLAKE);
    }

    #[test]
    fn in_still_air_a_flake_speeds_up_to_its_own_slow_speed_and_falls_straight() {
        let start = [0.3, 60.0, -0.2];
        let mut snow = open([10, 70, 10], vec![flake(start, 0.5, 4.0)], 1, SNOW, CALM);
        snow.advance((0.5 / TICK) as u32);
        assert_eq!(snow.flakes[0].at, start, "it waits until its time");
        let mut speeds = Vec::new();
        for t in 1..=90 {
            snow.advance((0.5 / TICK) as u32 + t);
            speeds.push(-snow.flakes[0].velocity[1]);
        }
        assert!(
            speeds.windows(2).all(|w| w[1] > w[0]),
            "it speeds up all the way"
        );
        assert!(speeds[0] < 0.5, "from rest: {}", speeds[0]);
        assert!(
            (speeds[89] - 4.0).abs() < 0.04,
            "and nears 4 cells a second: {}",
            speeds[89]
        );
        let at = snow.flakes[0].at;
        assert_eq!([at[0], at[2]], [start[0], start[2]], "no wind, no drift");
    }

    #[test]
    fn the_wind_pushes_flakes_both_ways_and_never_lifts_them() {
        let flakes = (0..30)
            .map(|n| flake([n as f32 * 0.6 - 9.0, 60.0, 0.0], 0.0, 4.0))
            .collect();
        let mut snow = open([30, 70, 30], flakes, 3, SNOW, AIR);
        let start: Vec<Vec3> = snow.flakes.iter().map(|f| f.at).collect();
        let (mut across, mut deep) = (0.0f32, 0.0f32);
        for t in 1..=240 {
            let before: Vec<f32> = snow.flakes.iter().map(|f| f.at[1]).collect();
            snow.advance(t);
            for (f, y) in snow.flakes.iter().zip(before) {
                assert!(f.landed || f.at[1] < y, "it never rises");
            }
            for (f, s) in snow.flakes.iter().zip(&start) {
                across = across.max((f.at[0] - s[0]).abs());
                deep = deep.max((f.at[2] - s[2]).abs());
            }
        }
        assert!(
            across > 1.0 && deep > 1.0,
            "drift across {across}, in depth {deep}"
        );
        // Each flake sways its own way.
        let xs: Vec<f32> = snow
            .flakes
            .iter()
            .zip(&start)
            .map(|(f, s)| f.at[0] - s[0])
            .collect();
        assert!(xs.iter().any(|&d| (d - xs[0]).abs() > 0.2));
    }

    #[test]
    fn the_same_seed_blows_the_same_way() {
        let path = |seed| {
            let mut snow = open(
                [30, 70, 30],
                vec![flake([0.0, 60.0, 0.0], 0.0, 4.0)],
                seed,
                SNOW,
                AIR,
            );
            (1..=120)
                .map(|t| {
                    snow.advance(t);
                    snow.flakes[0].at
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(path(5), path(5));
        assert_ne!(path(5), path(6));
    }

    #[test]
    fn a_flake_that_reaches_the_ground_lies_on_it_as_grains() {
        let mut snow = open(
            [10, 10, 10],
            vec![flake([0.0, 8.0, 0.0], 0.0, 5.0)],
            1,
            SNOW,
            AIR,
        );
        snow.settle();
        assert_eq!(snow.falling(1.0).count(), 0);
        assert_eq!(snow.grain_count(), GRAINS_PER_FLAKE);
        let lowest = snow.grains(1.0).map(|g| g.at[1]).fold(f32::MAX, f32::min);
        assert_eq!(lowest, STEP / 2.0);
    }
}
