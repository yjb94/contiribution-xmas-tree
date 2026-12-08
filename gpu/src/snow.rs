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
//! times are seconds since the snow began.

pub type Vec3 = [f32; 3];
/// A turn as the rows of its matrix.
pub type Turn = [[f32; 3]; 3];

/// The grid is this many steps to a cell.
pub const SPLIT: usize = 3;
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
/// A falling flake keeps its middle this far, in cells, from anything across, up and in depth;
/// the tips of its arms may brush past.
pub const REACH: f32 = 0.6;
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

const EMPTY: u16 = 0;
const SOLID: u16 = 1;
/// The box's sides stop snow, but nothing clings to them as it does to the tree.
const WALL: u16 = 2;
const FIRST_GRAIN: u16 = 3;

#[derive(Clone, Copy, Debug)]
struct Grain {
    at: [u16; 3],
    /// Where it was a tick earlier, to draw it on its way.
    was: [u16; 3],
    budget: u8,
    /// Steps fallen since it last rested; a new grain counts as having fallen.
    fell: u8,
    awake: bool,
    /// Where it was in its crystal when the crystal landed, and on which tick.
    clumped: Option<(Piece, u32)>,
}

#[derive(Clone)]
pub struct Snowfall {
    origin: Vec3,
    size: [usize; 3],
    cells: Vec<u16>,
    /// The lowest solid step in each column across and deep, to tell snow on the tree from snow on
    /// the ground.
    lowest: Vec<u16>,
    grains: Vec<Grain>,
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
}

impl Snowfall {
    /// Snow in a box from `origin` (its low corner, on the ground) `cells` across, high and deep,
    /// that takes flakes until it would hold `most` grains, their crystals facing the viewer that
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
        let size = cells.map(|c| c * SPLIT);
        let mut snow = Snowfall {
            origin,
            size,
            cells: vec![EMPTY; size[0] * size[1] * size[2]],
            lowest: vec![u16::MAX; size[0] * size[2]],
            grains: Vec::new(),
            flakes: Vec::new(),
            awake: Vec::new(),
            ticks: 0,
            landing: None,
            rng: seed,
            viscosity,
            air,
            gusts: [[[0.0; 3]; WAVES]; 2],
            most: most.min((u16::MAX - FIRST_GRAIN) as usize),
            facing,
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

    /// Lets a flake fall, unless the snow is full.
    pub fn add(&mut self, flake: Flake) -> bool {
        if self.room() == 0 {
            return false;
        }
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
        let span = |a: usize| {
            let lo = ((at[a] - REACH - self.origin[a]) / STEP + 1e-3).floor() as i64;
            let hi = ((at[a] + REACH - self.origin[a]) / STEP - 1e-3).floor() as i64;
            lo..=hi
        };
        !span(0)
            .any(|i| span(1).any(|j| span(2).any(|k| !matches!(self.get([i, j, k]), EMPTY | WALL))))
    }

    /// The nearest point to `at` that a flake can fall from, within the box's sides.
    pub fn inside(&self, at: Vec3) -> Vec3 {
        std::array::from_fn(|a| match a {
            1 => at[1],
            _ => at[a].clamp(
                self.origin[a] + REACH,
                self.origin[a] + self.size[a] as f32 * STEP - REACH,
            ),
        })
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

    /// How many more flakes it takes.
    pub fn room(&self) -> usize {
        (self.most / GRAINS_PER_FLAKE).saturating_sub(self.flakes.len())
    }

    pub fn flake_count(&self) -> usize {
        self.flakes.len()
    }

    /// Seconds since the snow began, at the last tick.
    pub fn seconds(&self) -> f32 {
        self.ticks as f32 * TICK
    }

    /// Makes solid every step whose centre lies within `lo` to `hi` and `inside`.
    pub fn fill(&mut self, lo: Vec3, hi: Vec3, inside: impl Fn(Vec3) -> bool) {
        let first = |a: usize| (((lo[a] - self.origin[a]) / STEP - 0.5).ceil().max(0.0)) as usize;
        let last = |a: usize| {
            ((((hi[a] - self.origin[a]) / STEP - 0.5).floor()) as i64).min(self.size[a] as i64 - 1)
        };
        for i in first(0) as i64..=last(0) {
            for j in first(1) as i64..=last(1) {
                for k in first(2) as i64..=last(2) {
                    let at = [i, j, k];
                    if inside(self.centre(at)) {
                        let n = self.index(at);
                        self.cells[n] = SOLID;
                        let column = k as usize * self.size[0] + i as usize;
                        self.lowest[column] = self.lowest[column].min(j as u16);
                    }
                }
            }
        }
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

    pub fn grain_count(&self) -> usize {
        self.grains.len()
    }

    /// The grains, `between` (0 to 1) of the way from the last tick to the next: square on their
    /// steps, or on their way there from the crystal they fell in.
    pub fn grains(&self, between: f32) -> impl Iterator<Item = Piece> + '_ {
        self.grains.iter().map(move |g| {
            let [a, b] = [
                self.centre(g.was.map(i64::from)),
                self.centre(g.at.map(i64::from)),
            ];
            let at = mix3(a, b, between);
            let square = Piece {
                at,
                size: GRAIN,
                spin: 0.0,
                tilt: [0.0; 2],
            };
            let Some((p, since)) = g.clumped else {
                return square;
            };
            let e = smooth(((self.ticks - since) as f32 + between) / SCATTER as f32);
            if e >= 1.0 {
                return square;
            }
            Piece {
                at: mix3(p.at, at, e),
                size: p.size + (GRAIN - p.size) * e,
                spin: p.spin * (1.0 - e),
                tilt: [p.tilt[0], p.tilt[1] * (1.0 - e)],
            }
        })
    }

    /// The cubes of the crystals that have let go and are still in the air, `between` (0 to 1) of
    /// the way from the last tick to the next.
    pub fn falling(&self, between: f32) -> impl Iterator<Item = Piece> + '_ {
        let now = (self.ticks as f32 + between) * TICK;
        self.flakes
            .iter()
            .filter(|f| !f.landed)
            .flat_map(move |f| self.crystal(f, mix3(f.was, f.at, between), now))
    }

    /// A crystal's cubes as they are drawn `now` around `centre`; none before it lets go. It grows
    /// over `GROW` from the width it let go at to its own, its plate facing the viewer, turning in
    /// its plane and fluttering more as it grows.
    fn crystal(&self, f: &Falling, centre: Vec3, now: f32) -> Vec<Piece> {
        let age = now - f.flake.from;
        if age < 0.0 {
            return Vec::new();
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
        PATTERNS[t.pattern]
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
            .collect()
    }

    /// The centres of the flakes still in the air.
    #[cfg(test)]
    pub fn in_air(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.flakes.iter().filter(|f| !f.landed).map(|f| f.at)
    }

    /// How many grains lie on the tree: above some part of it, not on the ground beside it.
    pub fn perched(&self) -> usize {
        self.grains
            .iter()
            .filter(|g| self.lowest[g.at[2] as usize * self.size[0] + g.at[0] as usize] < g.at[1])
            .count()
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
                if let Some(next) = self.fall(&mut flake, now) {
                    flake.at = next;
                } else {
                    flake.landed = true;
                    self.land(&flake);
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
    }

    /// Where a flake goes in a tick: gravity pulls it down and the air drags it toward the wind,
    /// which blows only across and in depth, so it never rises. The wind cannot push it into
    /// anything it is not in already, and it falls past what is beside it. None when its underside
    /// would reach something.
    fn fall(&self, flake: &mut Falling, now: f32) -> Option<Vec3> {
        let [wx, wz] = self.wind(now, flake.sway);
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
        if self.blocked([next[0], flake.at[1], next[2]]) && !self.blocked(flake.at) {
            for a in [0, 2] {
                next[a] = flake.at[a];
                flake.velocity[a] = 0.0;
            }
        }
        (!self.beneath(flake.at[1], next)).then_some(next)
    }

    /// Whether anything that holds lies under a flake centred at `at` that fell from the height
    /// `from`, in the steps its underside passed through on the way: the tree, the ground, or a
    /// grain that rests on something. A grain still falling holds nothing up.
    fn beneath(&self, from: f32, at: Vec3) -> bool {
        let step = |a: usize, v: f32| ((v - self.origin[a]) / STEP + 1e-3).floor() as i64;
        let span = |a: usize| step(a, at[a] - REACH)..=step(a, at[a] + REACH - 2e-3 * STEP);
        let fell = step(1, at[1] - REACH)..=step(1, from - REACH);
        let holds = |[i, j, k]: [i64; 3]| match self.get([i, j, k]) {
            EMPTY => false,
            SOLID | WALL => true,
            _ => self.get([i, j - 1, k]) != EMPTY,
        };
        span(0).any(|i| span(2).any(|k| fell.clone().any(|j| holds([i, j, k]))))
    }

    /// Whether a flake's middle, centred at `at`, would overlap anything.
    fn blocked(&self, at: Vec3) -> bool {
        let span = |a: usize| {
            let lo = ((at[a] - REACH - self.origin[a]) / STEP + 1e-3).floor() as i64;
            let hi = ((at[a] + REACH - self.origin[a]) / STEP - 1e-3).floor() as i64;
            lo..=hi
        };
        span(0).any(|i| span(1).any(|j| span(2).any(|k| self.get([i, j, k]) != EMPTY)))
    }

    /// A crystal that came to rest breaks into its cubes, each a grain on the step it is in, or the
    /// nearest free one, the lowest first. Each grain starts from where it was in the crystal.
    fn land(&mut self, flake: &Falling) {
        let mut pieces = self.crystal(flake, flake.at, self.ticks as f32 * TICK);
        pieces.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
        for piece in pieces {
            let step = [0, 1, 2].map(|a| {
                (((piece.at[a] - self.origin[a]) / STEP).floor() as i64)
                    .clamp(0, self.size[a] as i64 - 1)
            });
            self.add_grain(step, Some(piece));
        }
        self.landing = Some(self.ticks);
    }

    /// A new grain at `at`, or if snow is there already the nearest free step around it, else the
    /// first above it.
    fn add_grain(&mut self, at: [i64; 3], clumped: Option<Piece>) {
        let inside = |p: [i64; 3]| (0..3).all(|a| p[a] >= 0 && p[a] < self.size[a] as i64);
        let near = (-2i64..=2)
            .flat_map(|i| (-2i64..=2).flat_map(move |j| (-2i64..=2).map(move |k| [i, j, k])))
            .filter(|d| *d != [0, 0, 0])
            .map(|d| [at[0] + d[0], at[1] + d[1], at[2] + d[2]])
            .filter(|&p| inside(p) && self.get(p) == EMPTY)
            .min_by_key(|p| {
                (
                    (p[0] - at[0]).pow(2) + (p[1] - at[1]).pow(2) + (p[2] - at[2]).pow(2),
                    p[1],
                )
            });
        let mut at = if self.get(at) == EMPTY {
            at
        } else {
            near.unwrap_or(at)
        };
        while self.get(at) != EMPTY {
            at[1] += 1;
        }
        let at = [
            at[0] as u16,
            at[1].min(self.size[1] as i64 - 1) as u16,
            at[2] as u16,
        ];
        let id = self.grains.len();
        self.grains.push(Grain {
            at,
            was: at,
            budget: 0,
            fell: FRESH_FALL,
            awake: false,
            clumped: clumped.map(|p| (p, self.ticks)),
        });
        let n = self.index(at.map(i64::from));
        self.cells[n] = FIRST_GRAIN + id as u16;
        self.wake(id);
    }

    fn step(&mut self, g: usize) {
        let grain = self.grains[g];
        let [i, j, k] = grain.at.map(i64::from);
        self.grains[g].was = grain.at;
        if self.get([i, j - 1, k]) == EMPTY {
            self.grains[g].fell = grain.fell.saturating_add(1);
            self.move_grain(g, [i, j - 1, k]);
            return;
        }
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
        let mut ways = [[0i64; 2]; 8];
        let mut n = 0;
        for di in -1..=1 {
            for dk in -1..=1 {
                if (di, dk) != (0, 0)
                    && self.get([i + di, j, k + dk]) == EMPTY
                    && self.get([i + di, j - 1, k + dk]) == EMPTY
                {
                    ways[n] = [di, dk];
                    n += 1;
                }
            }
        }
        if n == 0 {
            return;
        }
        if self.random() < self.viscosity.slide {
            let [di, dk] = ways[(self.random() * n as f32) as usize % n];
            self.grains[g].budget -= 1;
            self.move_grain(g, [i + di, j - 1, k + dk]);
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
        // What rested on or beside the step it left may now drop or slide into it.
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
    }

    fn wake(&mut self, g: usize) {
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

    fn cells(snow: &Snowfall) -> Vec<[u16; 3]> {
        snow.grains.iter().map(|g| g.at).collect()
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
            assert_eq!(snow.get(at), FIRST_GRAIN + g as u16);
            assert!(
                snow.get([at[0], at[1] - 1, at[2]]) != EMPTY,
                "{at:?} rests on something"
            );
        }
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
                assert_eq!(
                    order(before.clone()),
                    order(after),
                    "the frame before it lands and the one after draw the same"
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
