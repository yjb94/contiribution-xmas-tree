//! Snow that settles on the tree. A flake falls through the air until it touches the tree, the
//! ground or snow already lying there, and breaks into grains on a grid `SPLIT` times finer than
//! the cells. Grains move like falling sand, only stickier: one with nothing under it drops; one
//! resting on something may slide down beside it, but only now and then, only a few times after it
//! lands, and seldom at all where it touches the tree. So snow heaps up steeper than sand would,
//! clings to the branches and spills over their ends to the tiers below and the ground.
//!
//! Every move takes a grain one step down, so the snow comes to rest. It runs in fixed ticks from
//! its own seed, so a run is the same at any frame rate. Units are cells, from the world's origin;
//! times are seconds since the snow began.

pub type Vec3 = [f32; 3];

/// A flake breaks into `SPLIT`³ grains.
pub const SPLIT: usize = 2;
pub const GRAINS_PER_FLAKE: usize = SPLIT * SPLIT * SPLIT;
const STEP: f32 = 1.0 / SPLIT as f32;
pub const TICK: f32 = 1.0 / 30.0;
/// A flake falls at most this many cells a tick, so it cannot pass a grain's step unseen.
const FASTEST: f32 = 0.9 * STEP;
/// A grain that falls this many steps before it lands may slide afresh.
const FRESH_FALL: u8 = 2;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flake {
    /// Its centre across and in depth.
    pub x: f32,
    pub z: f32,
    /// Its centre's height when it starts to fall, `from` seconds after the snow begins, and how
    /// fast it falls, in cells a second.
    pub top: f32,
    pub from: f32,
    pub speed: f32,
}

const EMPTY: u16 = 0;
const SOLID: u16 = 1;
const FIRST_GRAIN: u16 = 2;

#[derive(Clone, Copy, Debug)]
struct Grain {
    at: [u16; 3],
    /// Where it was a tick earlier, to draw it on its way.
    was: [u16; 3],
    budget: u8,
    /// Steps fallen since it last rested; a new grain counts as having fallen.
    fell: u8,
    awake: bool,
}

pub struct Snowfall {
    origin: Vec3,
    size: [usize; 3],
    cells: Vec<u16>,
    /// The lowest solid step in each column across and deep, to tell snow on the tree from snow on
    /// the ground.
    lowest: Vec<u16>,
    grains: Vec<Grain>,
    flakes: Vec<Flake>,
    landed: Vec<bool>,
    awake: Vec<usize>,
    ticks: u32,
    rng: u64,
    viscosity: Viscosity,
    most: usize,
}

impl Snowfall {
    /// Snow in a box from `origin` (its low corner, on the ground) `cells` across, high and deep,
    /// that takes flakes until it would hold `most` grains. Beyond the box's sides and below the
    /// ground snow cannot go; above it is open air.
    pub fn new(
        origin: Vec3,
        cells: [usize; 3],
        seed: u64,
        viscosity: Viscosity,
        most: usize,
    ) -> Snowfall {
        let size = cells.map(|c| c * SPLIT);
        Snowfall {
            origin,
            size,
            cells: vec![EMPTY; size[0] * size[1] * size[2]],
            lowest: vec![u16::MAX; size[0] * size[2]],
            grains: Vec::new(),
            flakes: Vec::new(),
            landed: Vec::new(),
            awake: Vec::new(),
            ticks: 0,
            rng: seed,
            viscosity,
            most: most.min((u16::MAX - FIRST_GRAIN) as usize),
        }
    }

    /// Lets a flake fall, unless the snow is full.
    pub fn add(&mut self, flake: Flake) -> bool {
        if self.room() == 0 {
            return false;
        }
        self.flakes.push(Flake {
            speed: flake.speed.min(FASTEST / TICK),
            ..flake
        });
        self.landed.push(false);
        true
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

    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    /// Every flake has landed and every grain is still.
    pub fn stopped(&self) -> bool {
        self.awake.is_empty() && self.landed.iter().all(|&l| l)
    }

    /// Runs the ticks up to the `ticks`th.
    pub fn advance(&mut self, ticks: u32) {
        while self.ticks < ticks {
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

    /// The grains' centres, `between` (0 to 1) of the way from the last tick to the next.
    pub fn grains(&self, between: f32) -> impl Iterator<Item = Vec3> + '_ {
        self.grains.iter().map(move |g| {
            let [a, b] = [self.centre(g.was.map(i64::from)), self.centre(g.at.map(i64::from))];
            [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * between)
        })
    }

    /// The centres of the flakes still in the air `seconds` after the snow began.
    pub fn falling(&self, seconds: f32) -> impl Iterator<Item = Vec3> + '_ {
        self.flakes
            .iter()
            .zip(&self.landed)
            .filter(move |(f, &landed)| !landed && seconds >= f.from)
            .map(move |(f, _)| [f.x, f.top - f.speed * (seconds - f.from), f.z])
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
            let flake = self.flakes[f];
            if self.landed[f] || now < flake.from {
                continue;
            }
            let bottom = flake.top - 0.5 - flake.speed * (now - flake.from);
            let row = ((bottom - self.origin[1]) / STEP).floor() as i64;
            if row >= self.size[1] as i64 {
                continue;
            }
            let [i0, k0] = self.footprint(flake);
            let touches = (0..SPLIT as i64)
                .any(|a| (0..SPLIT as i64).any(|b| self.get([i0 + a, row, k0 + b]) != EMPTY));
            if touches {
                self.landed[f] = true;
                for a in 0..SPLIT as i64 {
                    for b in 0..SPLIT as i64 {
                        for c in 1..=SPLIT as i64 {
                            self.add_grain([i0 + a, row + c, k0 + b]);
                        }
                    }
                }
            }
        }
        let mut order = std::mem::take(&mut self.awake);
        order.sort_by_key(|&g| (self.grains[g].at[1], g));
        for g in order {
            self.grains[g].awake = false;
            self.step(g);
        }
    }

    /// The first column and depth of a flake's grains.
    fn footprint(&self, f: Flake) -> [i64; 2] {
        let edge = |v: f32, a: usize| ((v - 0.5 - self.origin[a]) / STEP).round() as i64;
        let fit = |v: i64, a: usize| v.clamp(0, self.size[a] as i64 - SPLIT as i64);
        [fit(edge(f.x, 0), 0), fit(edge(f.z, 2), 2)]
    }

    /// A new grain at `at`, or the nearest free step above it if snow slid in first.
    fn add_grain(&mut self, at: [i64; 3]) {
        let mut at = at;
        while self.get(at) != EMPTY {
            at[1] += 1;
        }
        let at = [at[0] as u16, at[1].min(self.size[1] as i64 - 1) as u16, at[2] as u16];
        let id = self.grains.len();
        self.grains.push(Grain {
            at,
            was: at,
            budget: 0,
            fell: FRESH_FALL,
            awake: false,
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

    /// What is at a step: below the ground and beyond the sides is solid, above the box is air.
    fn get(&self, [i, j, k]: [i64; 3]) -> u16 {
        if j >= self.size[1] as i64 {
            EMPTY
        } else if j < 0
            || i < 0
            || k < 0
            || i >= self.size[0] as i64
            || k >= self.size[2] as i64
        {
            SOLID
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

    fn random(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAND: Viscosity = Viscosity {
        slide: 1.0,
        budget: u8::MAX,
        cling: 0.0,
    };

    /// A 20 x 30 x 20 box centred on the origin, a platform 4 cells square and 1 high standing
    /// 10 cells up in its middle.
    fn open(cells: [usize; 3], flakes: Vec<Flake>, seed: u64, viscosity: Viscosity) -> Snowfall {
        let half = [cells[0] as f32 / 2.0, 0.0, cells[2] as f32 / 2.0];
        let mut snow = Snowfall::new(half.map(|v| -v), cells, seed, viscosity, usize::MAX);
        for f in flakes {
            assert!(snow.add(f));
        }
        snow
    }

    fn ledge(flakes: Vec<Flake>, seed: u64, viscosity: Viscosity) -> Snowfall {
        let mut snow = open([20, 30, 20], flakes, seed, viscosity);
        snow.fill([-2.0, 10.0, -2.0], [2.0, 11.0, 2.0], |_| true);
        snow
    }

    fn shower(count: usize, spread: f32, seed: u64) -> Vec<Flake> {
        let mut rng = Snowfall::new([0.0; 3], [1, 1, 1], seed, SNOW, 0);
        (0..count)
            .map(|n| Flake {
                x: (rng.random() * 2.0 - 1.0) * spread,
                z: (rng.random() * 2.0 - 1.0) * spread,
                top: 32.0,
                from: n as f32 * 0.05,
                speed: 5.0 + rng.random() * 3.0,
            })
            .collect()
    }

    fn cells(snow: &Snowfall) -> Vec<[u16; 3]> {
        snow.grains.iter().map(|g| g.at).collect()
    }

    #[test]
    fn every_flake_becomes_its_grains_and_none_is_lost_or_inside_the_tree() {
        let mut snow = ledge(shower(60, 6.0, 1), 7, SNOW);
        for t in (0..2000).step_by(10) {
            snow.advance(t);
            let landed = snow.landed.iter().filter(|&&l| l).count();
            assert_eq!(snow.grain_count(), landed * GRAINS_PER_FLAKE);
        }
        assert!(snow.stopped());
        assert_eq!(snow.grain_count(), 60 * GRAINS_PER_FLAKE);
        let mut seen = std::collections::HashSet::new();
        for (g, at) in cells(&snow).into_iter().enumerate() {
            assert!(seen.insert(at), "two grains at {at:?}");
            let at = at.map(i64::from);
            assert_eq!(snow.get(at), FIRST_GRAIN + g as u16);
            assert!(snow.get([at[0], at[1] - 1, at[2]]) != EMPTY, "{at:?} rests on something");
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
        assert_eq!(snow.falling(1e6).count(), 0);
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

    /// Flakes dropped one after another on the same spot of open ground.
    fn heap(viscosity: Viscosity, seed: u64) -> (u16, f32) {
        let flakes = (0..40)
            .map(|n| Flake {
                x: 0.0,
                z: 0.0,
                top: 32.0,
                from: n as f32 * 0.3,
                speed: 6.0,
            })
            .collect();
        let mut snow = open([20, 30, 20], flakes, seed, viscosity);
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
    fn it_takes_flakes_until_it_is_full() {
        let flake = |from| Flake {
            x: 0.0,
            z: 0.0,
            top: 12.0,
            from,
            speed: 6.0,
        };
        let mut snow = Snowfall::new([-5.0, 0.0, -5.0], [10, 10, 10], 1, SNOW, 3 * GRAINS_PER_FLAKE + 5);
        assert!(snow.add(flake(0.0)) && snow.add(flake(0.5)));
        snow.settle();
        assert_eq!(snow.grain_count(), 2 * GRAINS_PER_FLAKE);
        // Snow that has stopped moves again for a flake that comes later, then stops again.
        assert!(snow.add(flake(snow.seconds())));
        assert!(!snow.stopped());
        assert!(!snow.add(flake(snow.seconds())), "full");
        assert_eq!(snow.room(), 0);
        snow.settle();
        assert_eq!(snow.grain_count(), 3 * GRAINS_PER_FLAKE);
    }

    #[test]
    fn a_flake_falls_through_the_air_until_it_lands() {
        let flake = Flake {
            x: 0.0,
            z: 0.0,
            top: 20.0,
            from: 1.0,
            speed: 5.0,
        };
        let mut snow = open([10, 10, 10], vec![flake], 1, SNOW);
        assert_eq!(snow.falling(0.5).count(), 0, "not yet");
        assert_eq!(snow.falling(2.0).next(), Some([0.0, 15.0, 0.0]));
        // Its bottom reaches the ground 19.5 cells down, at 4.9 s.
        snow.advance((4.8 / TICK) as u32);
        assert_eq!(snow.grain_count(), 0);
        snow.advance((5.0 / TICK) as u32);
        assert_eq!(snow.falling(5.0).count(), 0);
        assert_eq!(snow.grain_count(), GRAINS_PER_FLAKE);
        let lowest = snow.grains(1.0).map(|g| g[1]).fold(f32::MAX, f32::min);
        assert_eq!(lowest, STEP / 2.0, "its grains lie on the ground");
    }
}
