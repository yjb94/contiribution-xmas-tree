//! The tree as pieces in space, built once from the scene. Every cell but the star's stands as the
//! blocks its stack names, from behind the grid to in front of it; the data module turned each row
//! about the axis and shaded the blocks by the same light as the leaves.
//!
//! The pieces also know how they enter (`intro.rs`). The calendar is one board of thin tiles: an
//! ornament day pops into its ball where it lies, then the board rises whole overhead as the camera
//! turns, to lie level across the top of the 3D view as the sky. The green days drop from it to
//! their cells, the lowest rows first, and the rest of the tree grows in around them. The days
//! without a contribution stay in the sky and let go one by one, each a crystal of snow that falls
//! through the snow (`snow.rs`), which the tree and the ground stop.

use std::f32::consts::FRAC_PI_2;

use crate::intro::{self, Calendar, Timeline, FALL, GROW, LIFT, SPREAD, STAGGER};
use crate::scene::{Cell, Kind, Rgb, Scene, Spot};
use crate::snow::{self, Flake, Snowfall};
use crate::view::{smoothstep, turn, turning, Camera, Framing, Vec3, PITCH, YAW};

/// An ornament's ball is this many cells across, its centre this far in front of its cell's
/// front block.
const BALL: f32 = 1.2;
const BALL_OUT: f32 = 0.3;
/// The star's points reach this far beyond its cells, and it turns this far from the viewer.
const STAR_REACH: f32 = 0.7;
const STAR_FACING: f32 = YAW - 0.4;
/// How much trunk the 3D view shows below the lowest leaves, in cells.
const TRUNK_SHOWN: f32 = 2.5;
/// A snowflake is a crystal of cubes about 1.3 cells across, its cubes a little closer or farther
/// apart each. It falls in still air at its own speed between these, in cells a second.
/// The snow reaches this far above the grid, and has room to spread in depth beyond the tree, so
/// its heaps slope away before the box's walls would cut them.
pub const FLAKE: f32 = 1.0;
pub(crate) const FLAKE_SIZES: (f32, f32) = (0.95, 1.2);
pub(crate) const TERMINAL: (f32, f32) = (3.5, 5.5);
const SNOW_BEYOND: f32 = 3.0;
const SNOW_ABOVE: f32 = 3.0;
const SNOW_SPREAD: f32 = 5.0;
/// A tap lets this many flakes go where it touched, a little apart across a spot this many cells
/// wide, one after another this many seconds apart; a press held lets one more go as often for as
/// long as it is held. From the keyboard they start this far above the top of the tree.
pub const DROPS: usize = 6;
const DROP_SPREAD: f32 = 1.2;
pub const DROP_EVERY: f32 = 0.08;
const DROP_ABOVE: f32 = 1.5;

/// Seconds into the gathering that the trunk starts to rise, a row at a time: as the sky comes to
/// rest, so it stands by the time the first green days land. The blocks behind a cell's front grow
/// in once it has landed, from the front back, a block per `BEHIND`.
const TRUNK_FROM: f32 = LIFT - 0.2;
const TRUNK_ROW: f32 = 0.08;
const BEHIND: f32 = 0.04;
/// The star spins in over `STAR_OVER`, from this long before the last green day lands.
const STAR_EARLY: f32 = 0.2;
const STAR_OVER: f32 = 0.9;
/// A popped ball in the calendar is this many squares across and stands this far in front of them.
/// The square shrinks away beneath it over `SHRINK` while it turns from the day's green to its own
/// colour over `TINT`.
const POP: f32 = 1.6;
const POP_OUT: f32 = 0.5;
const SHRINK: f32 = 0.12;
const TINT: f32 = 0.15;
/// A calendar square is a tile this thick, as a share of its side, so the sky lies thin.
const TILE: f32 = 0.25;
/// The sky's far edge lies this far below the top of the 3D view, in clip units, unless the
/// surface puts it elsewhere.
pub const SKY_TOP: f32 = 0.03;
/// The year's flakes let go from the sky from `RELEASE_FROM` seconds on the snow's clock, each its
/// `delay` (0 to 4 s, from the data module) times `RELEASE_PER` later, or, for one over the tree, as
/// soon as the tree beneath it will be whole when it gets there if that is later: those whose turn
/// came while the tree was still gathering all let go then, so the snow starts in earnest. An empty day whitens over `WHITEN` before it lets go,
/// and its square shrinks away over `CRACK` as its crystal grows out of it.
const RELEASE_FROM: f32 = 0.3;
const RELEASE_PER: f32 = 2.5;
const WHITEN: f32 = 0.3;
const CRACK: f32 = 0.15;

/// What the shader draws for a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A cube, a cell wide at size 1.
    Block,
    /// A ball in the 3D view, a flat disc in the calendar.
    Ball,
    /// A five-pointed star, `size` cells from its centre to a point.
    Star,
}

/// Which view a piece belongs to; it grows in as the view turns toward it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Both,
    Deep,
    Flat,
}

/// How a piece enters during the intro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Enter {
    /// It grows in from nothing, starting this many seconds into the gathering, for so long.
    Grow { from: f32, over: f32 },
    /// It is a green day's square, which rises with the calendar into the sky, leaves it then and
    /// lands here `FALL` later.
    Fall { from: Vec3, rgb: Rgb, leave: f32 },
    /// It is the `nth` ornament day's ball, which pops from its square in the calendar during the
    /// highlight, rises with it and falls like a `Fall`, rounding as it comes.
    Pop {
        from: Vec3,
        rgb: Rgb,
        nth: usize,
        leave: f32,
    },
}

impl Enter {
    /// Seconds into the gathering that it is whole.
    fn whole(&self) -> f32 {
        match *self {
            Enter::Grow { from, over } => from + over,
            Enter::Fall { leave, .. } | Enter::Pop { leave, .. } => leave + FALL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub look: Look,
    pub fold: Fold,
    pub rgb: Rgb,
    pub at: Vec3,
    pub size: f32,
    /// Cells the piece reaches below its cell in the 3D view.
    pub below: f32,
    pub enter: Enter,
}

impl Piece {
    /// Its box in the 3D view: centre and half size.
    fn bounds(&self) -> (Vec3, Vec3) {
        let [x, y, z] = self.at;
        let half = match self.look {
            Look::Block | Look::Ball => self.size / 2.0,
            Look::Star => self.size,
        };
        (
            [x, y - self.below / 2.0, z],
            [half, half + self.below / 2.0, half],
        )
    }

    /// Whether the snow lands on it.
    fn solid(&self) -> bool {
        self.fold == Fold::Both || self.look == Look::Star
    }
}

/// A piece as the shader draws it in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub at: Vec3,
    pub size: f32,
    pub below: f32,
    /// The star's turn about the vertical, in radians.
    pub spin: f32,
    /// How far it takes on the calendar's flat look: a block inset and rounded as a day's square, a
    /// ball flattened into a disc.
    pub boxed: f32,
    pub rgb: Rgb,
    /// A block's tip after its spin, as a grain of snow tumbles: about which level axis, how far.
    pub tilt: [f32; 2],
    /// A block's depth before it turns, as a share of its side.
    pub thick: f32,
    /// Snow, which the light falls on softly.
    pub snow: bool,
}

#[derive(Default)]
pub struct Posed {
    pub blocks: Vec<Instance>,
    pub balls: Vec<Instance>,
    pub stars: Vec<Instance>,
}

/// A snowflake lets go from the sky at `start`, `lets_go` seconds on the snow's clock: from its
/// empty day's square, or from the sky alone for a flake without one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snowflake {
    from: Option<(Vec3, Rgb)>,
    start: Vec3,
    lets_go: f32,
    terminal: f32,
    size: f32,
}

/// A day without a contribution that does not become snow: it fades from the sky then, on the
/// snow's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leftover {
    at: Vec3,
    rgb: Rgb,
    fade: f32,
}

pub struct World {
    pub columns: f32,
    pub rows: f32,
    pub pieces: Vec<Piece>,
    pub snow: Vec<Snowflake>,
    pub days: usize,
    pub timeline: Timeline,
    leftovers: Vec<Leftover>,
    square: f32,
    pub snow_rgb: Rgb,
    /// The snow with the tree and the ground in its way and the year's flakes waiting.
    snowfall: Snowfall,
    pub framing: Framing,
    /// The middle of the calendar once it lies in the sky.
    sky: Vec3,
    seed: u64,
}

/// The calendar's turn `lifted` (0 to 1) of the way into the sky: turned with the camera and tipped
/// back, its far edge first, to lie level; as the shader's spin and tilt.
fn board_turn(lifted: f32) -> (f32, [f32; 2]) {
    let spin = YAW * lifted;
    (spin, [-spin, -FRAC_PI_2 * lifted])
}

impl World {
    #[cfg(test)]
    pub fn new(scene: &Scene, seed: u64) -> World {
        World::under(scene, seed, 1.0 - SKY_TOP)
    }

    /// The world with the sky's far edge as high on the 3D view as `sky_top`, in its clip units.
    pub fn under(scene: &Scene, seed: u64, sky_top: f32) -> World {
        let columns = scene.columns as f32;
        let rows = scene.rows as f32;
        let ground = ground(scene);
        let last_trunk = (0..scene.rows)
            .rev()
            .find(|&r| scene.row(r).iter().flatten().any(|c| c.kind == Kind::Trunk))
            .unwrap_or(0);
        // Green days leave the sky a row at a time from the lowest, each a little after its row.
        let leafy = |r: usize| {
            scene
                .row(r)
                .iter()
                .flatten()
                .any(|c| matches!(c.kind, Kind::Leaf | Kind::Ornament))
        };
        let lowest = (0..scene.rows).rev().find(|&r| leafy(r)).unwrap_or(0);
        let highest = (0..scene.rows).find(|&r| leafy(r)).unwrap_or(0);
        let leave = |spot: Spot| {
            let share = (lowest - spot.row.min(lowest)) as f32 / (lowest - highest).max(1) as f32;
            let n = (spot.row * scene.columns + spot.column) as u64;
            LIFT + SPREAD * share + STAGGER * noise(seed, (2 << 32) + n)
        };
        let star_from = LIFT + SPREAD + STAGGER + FALL - STAR_EARLY;
        let mut pieces = Vec::new();
        // The piece at each cell's front, where a day lands.
        let mut front = vec![None; scene.columns * scene.rows];
        let mut star: Vec<(Vec3, Rgb)> = Vec::new();
        for row in 0..scene.rows {
            for column in 0..scene.columns {
                let spot = Spot { column, row };
                let Some(Cell { kind, rgb }) = scene.cell(spot) else {
                    continue;
                };
                let at = [
                    column as f32 + 0.5 - columns / 2.0,
                    rows / 2.0 - row as f32 - 0.5,
                    0.0,
                ];
                let blocks = scene.blocks(spot);
                let deep = (blocks.len() / 2) as i32;
                let below = if kind == Kind::Trunk && row + 1 == scene.rows {
                    ground
                } else {
                    0.0
                };
                // A leaf's front lands then and the blocks behind it grow in after it.
                let landed = leave(spot) + FALL;
                let from = |z: i32| match kind {
                    Kind::Trunk => {
                        TRUNK_FROM
                            + TRUNK_ROW * (last_trunk - row) as f32
                            + BEHIND * (deep - z) as f32
                    }
                    _ if z == deep => landed - GROW,
                    _ => landed + BEHIND * (deep - z) as f32,
                };
                let stack = blocks.into_iter().zip(-deep..).map(|(rgb, z)| Piece {
                    look: Look::Block,
                    fold: Fold::Both,
                    rgb,
                    at: [at[0], at[1], z as f32],
                    size: 1.0,
                    below,
                    enter: Enter::Grow {
                        from: from(z),
                        over: GROW,
                    },
                });
                match kind {
                    Kind::Leaf | Kind::Trunk => pieces.extend(stack),
                    Kind::Ornament => {
                        pieces.extend(stack);
                        pieces.push(Piece {
                            look: Look::Ball,
                            fold: Fold::Both,
                            rgb,
                            at: [at[0], at[1], deep as f32 + BALL_OUT],
                            size: BALL,
                            below: 0.0,
                            enter: Enter::Grow {
                                from: landed - GROW,
                                over: GROW,
                            },
                        });
                    }
                    Kind::Star => {
                        star.push((at, rgb));
                        pieces.push(Piece {
                            look: Look::Block,
                            fold: Fold::Flat,
                            rgb,
                            at,
                            size: 1.0,
                            below: 0.0,
                            enter: Enter::Grow {
                                from: star_from,
                                over: GROW,
                            },
                        });
                    }
                }
                front[row * scene.columns + column] = Some(pieces.len() - 1);
            }
        }
        if let Some(&(_, rgb)) = star.first() {
            let (lo, hi) = star
                .iter()
                .fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), (at, _)| {
                    (
                        [lo[0].min(at[0]), lo[1].min(at[1])],
                        [hi[0].max(at[0]), hi[1].max(at[1])],
                    )
                });
            pieces.push(Piece {
                look: Look::Star,
                fold: Fold::Deep,
                rgb,
                at: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0],
                size: (hi[0] - lo[0]).max(hi[1] - lo[1]) / 2.0 + 0.5 + STAR_REACH,
                below: 0.0,
                enter: Enter::Grow {
                    from: star_from,
                    over: STAR_OVER,
                },
            });
        }

        let calendar = Calendar::new(columns, scene.weeks());
        let mut leftovers = Vec::new();
        let mut becomes_snow = vec![false; scene.days.len()];
        for f in &scene.flakes {
            if let Some(d) = f.day {
                becomes_snow[d] = true;
            }
        }
        let mut balls = 0;
        for (i, day) in scene.days.iter().enumerate() {
            let at = calendar.at(day.week, day.weekday);
            if let Some(home) = day.home {
                if let Some(p) = front[home.spot.row * scene.columns + home.spot.column] {
                    let leave = leave(home.spot);
                    pieces[p].enter = if home.ornament {
                        balls += 1;
                        Enter::Pop {
                            from: at,
                            rgb: day.rgb,
                            nth: balls - 1,
                            leave,
                        }
                    } else {
                        Enter::Fall {
                            from: at,
                            rgb: day.rgb,
                            leave,
                        }
                    };
                }
            } else if !becomes_snow[i] {
                leftovers.push(Leftover {
                    at,
                    rgb: day.rgb,
                    fade: RELEASE_FROM + 4.0 * RELEASE_PER * noise(seed, (3 << 32) + i as u64),
                });
            }
        }
        let gather = pieces.iter().map(|p| p.enter.whole()).fold(LIFT, f32::max);

        // The calendar lies in the sky turned square to the view, so the snow falls from a band
        // across it; the snow's box reaches under all of it.
        let half = columns / 2.0;
        let edge = calendar.half();
        let (spin, tilt) = board_turn(1.0);
        let corners: Vec<Vec3> = [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]]
            .iter()
            .map(|[u, v]| turning(spin, tilt, [u * edge[0], v * edge[1], 0.0]))
            .collect();
        let deep = widest(scene) as f32 + SNOW_BEYOND;
        let floor = -rows / 2.0 - ground;
        let framing = Framing::fit(
            columns,
            rows,
            pieces
                .iter()
                .filter(|p| p.fold != Fold::Flat)
                .map(Piece::bounds)
                .chain(
                    corners
                        .iter()
                        .map(|c| ([c[0], floor + FLAKE / 2.0, c[2]], [FLAKE / 2.0; 3])),
                ),
        );
        let reach = |a: usize| corners.iter().map(|c| c[a].abs()).fold(0.0, f32::max) + 1.0;
        let depth = (deep.ceil() + SNOW_SPREAD).max(reach(2).ceil());
        // As wide as the 3D view, so snow that starts or blows anywhere in sight has room.
        let wider =
            ((half / framing.zoom.max(0.5) - half).ceil() + 1.0).max((reach(0) - half).ceil());
        let mut snowfall = Snowfall::new(
            [-half - wider, floor, -depth - 0.5],
            [
                scene.columns + 2 * wider as usize,
                (rows + ground + SNOW_ABOVE).ceil() as usize,
                2 * depth as usize + 1,
            ],
            seed,
            snow::SNOW,
            snow::AIR,
            usize::MAX,
            turn(YAW, PITCH),
        );
        stand(&pieces, &mut snowfall);
        snowfall.keep_off_the_tree();

        // The sky's height puts its far edge at `sky_top` on the 3D view.
        let view = Camera::at(framing, columns, rows, 0.0);
        let far = turning(spin, tilt, [0.0, edge[1], 0.0]);
        let clip = |h: f32| view.project([far[0], h + far[1], far[2]])[1];
        let sky = [0.0, (sky_top - clip(0.0)) / (clip(1.0) - clip(0.0)), 0.0];
        let in_sky = |p: Vec3| {
            let q = turning(spin, tilt, p);
            [sky[0] + q[0], sky[1] + q[1], sky[2] + q[2]]
        };

        let snow: Vec<Snowflake> = scene
            .flakes
            .iter()
            .enumerate()
            .map(|(n, f)| {
                let from = f.day.map(|d| {
                    let day = &scene.days[d];
                    (calendar.at(day.week, day.weekday), day.rgb)
                });
                let start = match from {
                    Some((at, _)) => in_sky(at),
                    None => in_sky([
                        (f.column - half).clamp(-edge[0], edge[0]),
                        f.depth * edge[1],
                        0.0,
                    ]),
                };
                let start = snowfall.inside(start);
                let terminal = between(TERMINAL, noise(seed, 2 * n as u64));
                Snowflake {
                    from,
                    start,
                    lets_go: (RELEASE_FROM + f.delay * RELEASE_PER)
                        .max(ready(&pieces, start, terminal)),
                    terminal,
                    size: between(FLAKE_SIZES, noise(seed, 2 * n as u64 + 1)),
                }
            })
            .collect();
        for f in &snow {
            snowfall.add(Flake {
                at: f.start,
                from: f.lets_go,
                terminal: f.terminal,
                // A day's crystal grows out of its square; the others from a speck.
                held: if f.from.is_some() {
                    calendar.square
                } else {
                    0.0
                },
                size: f.size,
            });
        }
        World {
            columns,
            rows,
            pieces,
            snow,
            days: scene.days.len(),
            timeline: Timeline::new(balls, gather),
            leftovers,
            square: calendar.square,
            snow_rgb: scene.snow,
            snowfall,
            framing,
            sky,
            seed,
        }
    }

    /// The flakes the `n`th tap lets go, from `now` seconds into the snow: the first `DROPS` a
    /// press lets go, `DROP_EVERY` apart.
    #[cfg(test)]
    pub fn dropped(
        &self,
        snow: &Snowfall,
        clip: Option<[f32; 2]>,
        t: f32,
        n: u64,
        now: f32,
    ) -> Vec<Flake> {
        (0..DROPS)
            .map(|k| self.drop(snow, clip, t, n, k, now + k as f32 * DROP_EVERY))
            .collect()
    }

    /// The `k`th flake the `n`th press lets go, `from` seconds into the snow, around where it
    /// touched the view at `t` (0 the 3D view, 1 flat) at `clip`: on the plane through the tree's
    /// axis square to the view, or,
    /// where anything stands in front of that, just in front of it, so it shows where the press was
    /// and is not buried in the tree. From the keyboard (None), just above the top of the tree.
    /// `snow` is the snow as it lies now.
    pub fn drop(
        &self,
        snow: &Snowfall,
        clip: Option<[f32; 2]>,
        t: f32,
        n: u64,
        k: usize,
        from: f32,
    ) -> Flake {
        let view = self.camera(t);
        let [across, _, eye] = turn(YAW * (1.0 - t), PITCH * (1.0 - t));
        let spot = match clip {
            Some(clip) => {
                let a = view.unproject(clip, 0.0);
                let b = view.unproject(clip, 1.0);
                // The axis plane holds the vertical and the view's across: eye[0] x + eye[2] z = 0.
                let z = -(eye[0] * a[0] + eye[2] * a[2])
                    / (eye[0] * (b[0] - a[0]) + eye[2] * (b[2] - a[2]));
                view.unproject(clip, z)
            }
            None => {
                let top = self
                    .pieces
                    .iter()
                    .map(|p| p.bounds())
                    .map(|(c, h)| c[1] + h[1])
                    .fold(f32::MIN, f32::max);
                [0.0, top + DROP_ABOVE, 0.0]
            }
        };
        let draw = |i: u64| noise(self.seed, (1 << 32) + (n << 24) + k as u64 * 8 + i);
        let (u, v) = ((draw(0) - 0.5) * DROP_SPREAD, (draw(1) - 0.5) * DROP_SPREAD);
        let at: Vec3 =
            std::array::from_fn(|a| spot[a] + u * across[a] + if a == 1 { v } else { 0.0 });
        // From well toward the eye back to the plane, the last place clear of everything: a cell at
        // a time, then a tenth. What a flake must keep clear of is wider than a cell every way, so
        // the long steps step over none of it.
        let toward = |d: f32| -> Vec3 { std::array::from_fn(|a| at[a] + d * eye[a]) };
        let reach = 4.0 * self.columns.max(self.rows);
        let mut d = reach;
        while d > 1.0 && snow.clear(toward(d - 1.0)) {
            d -= 1.0;
        }
        while d > 0.0 && snow.clear(toward(d - 0.1)) {
            d -= 0.1;
        }
        let at = if d <= 0.0 { at } else { toward(d) };
        Flake {
            at: snow.inside(at),
            from,
            terminal: between(TERMINAL, draw(2)),
            held: 0.0,
            size: between(FLAKE_SIZES, draw(3)),
        }
    }

    /// The snow as it is when the sky lies still: the tree and the ground in its way, the year's
    /// flakes waiting to let go.
    pub fn snowfall(&self) -> Snowfall {
        self.snowfall.clone()
    }

    /// The snow's grains and the crystals still in the air, `between` (0 to 1) of the way to the
    /// snow's next tick.
    pub fn pose_snow(&self, snow: &Snowfall, between: f32, posed: &mut Posed) {
        posed.blocks.extend(
            snow.grains(between)
                .chain(snow.falling(between))
                .map(|p| Instance {
                    at: p.at,
                    size: p.size,
                    below: 0.0,
                    spin: p.spin,
                    boxed: 0.0,
                    rgb: self.snow_rgb,
                    tilt: p.tilt,
                    thick: 1.0,
                    snow: true,
                }),
        );
    }

    pub fn camera(&self, t: f32) -> Camera {
        Camera::at(self.framing, self.columns, self.rows, t)
    }

    /// A day's square in the calendar at `at`, `lifted` (0 to 1) of the way into the sky.
    fn tile(&self, at: Vec3, lifted: f32, size: f32, rgb: Rgb, t: f32) -> Instance {
        let (spin, tilt) = board_turn(lifted);
        let q = turning(spin, tilt, at);
        Instance {
            at: [0, 1, 2].map(|a| self.sky[a] * lifted + q[a]),
            size,
            below: 0.0,
            spin,
            boxed: t,
            rgb,
            tilt,
            thick: TILE,
            snow: false,
        }
    }

    /// Every piece with the camera at `t`, 0 the 3D view and 1 flat, `s` seconds into the intro.
    pub fn pose(&self, t: f32, s: f32) -> Posed {
        let g = self.timeline.gathering(s);
        let lifted = self.timeline.lifted(s);
        let snowing = self.timeline.snowing(s);
        let flat = smoothstep(0.2, 0.8, t);
        let mut posed = Posed::default();
        for p in &self.pieces {
            let folded = match p.fold {
                Fold::Both => 1.0,
                Fold::Deep => 1.0 - flat,
                Fold::Flat => flat,
            };
            let mut instance = Instance {
                at: p.at,
                size: p.size * folded,
                below: p.below,
                spin: if p.look == Look::Star {
                    STAR_FACING
                } else {
                    0.0
                },
                boxed: t,
                rgb: p.rgb,
                tilt: [0.0; 2],
                thick: 1.0,
                snow: false,
            };
            match p.enter {
                Enter::Grow { from, over } => {
                    let grown = intro::grown(g, from, over);
                    instance.size *= grown;
                    if p.look == Look::Star {
                        instance.spin -= std::f32::consts::TAU * (1.0 - grown);
                    }
                }
                Enter::Fall { from, rgb, leave } => {
                    let f = ((g - leave) / FALL).clamp(0.0, 1.0);
                    if f < 1.0 {
                        let tile = self.tile(from, lifted, self.square, rgb, t);
                        instance = dropping(tile, instance, f);
                        instance.rgb = mix_rgb(rgb, p.rgb, f);
                    }
                }
                Enter::Pop {
                    from,
                    rgb,
                    nth,
                    leave,
                } => {
                    let since = self.timeline.popping(nth, s);
                    let left = 1.0 - smoothstep(0.0, SHRINK, since);
                    if left > 0.0 {
                        posed
                            .blocks
                            .push(self.tile(from, lifted, self.square * left, rgb, t));
                    }
                    let f = ((g - leave) / FALL).clamp(0.0, 1.0);
                    if f < 1.0 {
                        let popped = POP * self.square * intro::spring(since);
                        let mut ball =
                            self.tile([from[0], from[1], POP_OUT], lifted, popped, rgb, 1.0);
                        ball.rgb = mix_rgb(rgb, p.rgb, smoothstep(0.0, TINT, since));
                        instance = dropping(ball, instance, f);
                        instance.boxed = 1.0 - f;
                    }
                }
            }
            if instance.size <= 0.0 {
                continue;
            }
            match p.look {
                Look::Block => posed.blocks.push(instance),
                Look::Ball => posed.balls.push(instance),
                Look::Star => posed.stars.push(instance),
            }
        }
        for l in &self.leftovers {
            let left = 1.0 - smoothstep(0.0, GROW, snowing - l.fade);
            if left > 0.0 {
                posed
                    .blocks
                    .push(self.tile(l.at, lifted, self.square * left, l.rgb, t));
            }
        }
        // An empty day's square rises into the sky with the rest, whitens there just before it
        // lets go, and shrinks away as its crystal grows out of it.
        for f in &self.snow {
            let Some((at, rgb)) = f.from else {
                continue;
            };
            let since = snowing - f.lets_go;
            let left = 1.0 - smoothstep(0.0, CRACK, since);
            if left > 0.0 {
                let white = smoothstep(-WHITEN, 0.0, since);
                posed.blocks.push(self.tile(
                    at,
                    lifted,
                    self.square * left,
                    mix_rgb(rgb, self.snow_rgb, white),
                    t,
                ));
            }
        }
        posed
    }
}

/// A piece `f` (0 to 1) of its way down from the sky, as `from` there to `to` on the tree: it slips
/// off sideways and falls faster as it comes, growing from a tile into a block and turning from the
/// sky's turn to none. A block tipped a quarter turn looks as one not tipped at all.
fn dropping(from: Instance, to: Instance, f: f32) -> Instance {
    let spin = from.spin * (1.0 - f);
    Instance {
        at: [
            from.at[0] + (to.at[0] - from.at[0]) * f,
            from.at[1] + (to.at[1] - from.at[1]) * f * f,
            from.at[2] + (to.at[2] - from.at[2]) * f,
        ],
        size: from.size + (to.size - from.size) * f,
        spin,
        tilt: [-spin, from.tilt[1]],
        thick: from.thick + (to.thick - from.thick) * f,
        ..to
    }
}

/// When, on the snow's clock, a flake at `start` that falls at most `terminal` cells a second may
/// let go without meeting any part of the tree before that part is whole: by the soonest it could
/// fall to a piece's top and drift with the strongest wind to beside it, the piece is there.
fn ready(pieces: &[Piece], start: Vec3, terminal: f32) -> f32 {
    let wind = snow::AIR.gust + snow::AIR.sway;
    pieces
        .iter()
        .filter(|p| p.solid())
        .map(|p| {
            let (c, h) = p.bounds();
            let fall = ((start[1] - snow::REACH - c[1] - h[1]) / terminal).max(0.0);
            let apart = ((start[0] - c[0]).powi(2) + (start[2] - c[2]).powi(2)).sqrt();
            let drift = ((apart - h[0].max(h[2]) - snow::REACH - 0.2) / wind).max(0.0);
            p.enter.whole() - LIFT - fall.max(drift)
        })
        .fold(f32::MIN, f32::max)
}

/// Makes the tree solid to the snow: its blocks (the trunk's down to the ground), its balls and
/// its star.
fn stand(pieces: &[Piece], snow: &mut Snowfall) {
    for p in pieces {
        let [x, y, z] = p.at;
        match p.look {
            Look::Block if p.fold == Fold::Both => {
                let h = p.size / 2.0;
                snow.fill(
                    [x - h, y - h - p.below, z - h],
                    [x + h, y + h, z + h],
                    |_| true,
                );
            }
            Look::Ball => {
                let r = p.size / 2.0;
                snow.fill([x - r, y - r, z - r], [x + r, y + r, z + r], |q| {
                    (0..3).map(|i| (q[i] - p.at[i]).powi(2)).sum::<f32>() <= r * r
                });
            }
            Look::Star => {
                let r = p.size;
                let (sy, cy) = STAR_FACING.sin_cos();
                snow.fill([x - r, y - r, z - r], [x + r, y + r, z + r], |q| {
                    let [dx, dy, dz] = [q[0] - x, q[1] - y, q[2] - z];
                    let (across, deep) = (cy * dx - sy * dz, sy * dx + cy * dz);
                    deep.abs() <= STAR_THICK * r && in_star(across / r, dy / r)
                });
            }
            Look::Block => {}
        }
    }
}

/// A number from 0 to 1 drawn from `seed` for the `n`th use.
pub(crate) fn noise(seed: u64, n: u64) -> f32 {
    let mut z = seed ^ n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

pub(crate) fn between((lo, hi): (f32, f32), at: f32) -> f32 {
    lo + (hi - lo) * at
}

/// The star's thickness either side of its plane, for the snow, as a share of its reach.
const STAR_THICK: f32 = 0.16;

/// Whether a point lies in the star's outline (`rim` in the shader), a point's reach from its
/// centre being 1.
fn in_star(x: f32, y: f32) -> bool {
    let rim = |k: usize| {
        let angle = std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        let r = if k.is_multiple_of(2) { 1.0 } else { 0.45 };
        (angle.cos() * r, angle.sin() * r)
    };
    let mut inside = false;
    for k in 0..10 {
        let ((ax, ay), (bx, by)) = (rim(k), rim((k + 1) % 10));
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
            inside = !inside;
        }
    }
    inside
}

pub(crate) fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// The farthest any leaf, ornament or trunk cell lies from the axis, in columns.
fn widest(scene: &Scene) -> i32 {
    (0..scene.rows)
        .flat_map(|row| scene.row(row).iter().enumerate())
        .filter(|(_, c)| c.is_some_and(|c| c.kind != Kind::Star))
        .map(|(x, _)| (x as i32 - scene.axis as i32).abs())
        .max()
        .unwrap_or(0)
}

/// How far below the grid the 3D view stands the trunk, so it shows under the lowest leaves,
/// which reach out over it and hide it from a view that looks down.
fn ground(scene: &Scene) -> f32 {
    let axis = scene.axis as i32;
    let reach = |row: usize, kinds: &[Kind]| {
        scene
            .row(row)
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_some_and(|c| kinds.contains(&c.kind)))
            .map(|(x, _)| (x as i32 - axis).abs())
            .max()
    };
    let trunk_rows: Vec<usize> = (0..scene.rows)
        .filter(|&r| reach(r, &[Kind::Trunk]).is_some())
        .collect();
    let Some(&top) = trunk_rows.first() else {
        return 0.0;
    };
    let Some(leaves) = (0..top)
        .rev()
        .find_map(|r| reach(r, &[Kind::Leaf, Kind::Ornament]))
    else {
        return 0.0;
    };
    let trunk = trunk_rows
        .iter()
        .filter_map(|&r| reach(r, &[Kind::Trunk]))
        .max()
        .unwrap_or(0);
    let (sp, cp) = PITCH.sin_cos();
    let shown = (TRUNK_SHOWN + sp * (leaves - trunk) as f32) / cp - trunk_rows.len() as f32;
    // On the snow's grid of half cells, so snow lies on the ground where the trunk stands.
    (shown.max(0.0) * 2.0).ceil() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intro::{HIGHLIGHT, HOLD};
    use crate::view::{turn, PITCH, YAW};

    const DONE: f32 = f32::INFINITY;
    const HEAD: &str = "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\npaint m leaf 00aa00\npaint o ornament ff0000\npaint s star ffff00\npaint t trunk 884400\npaint e empty 333333\n";

    fn scene(rows: &[&str]) -> Scene {
        let mut text = String::from(HEAD);
        for r in rows {
            text += &format!("row {r}\n");
        }
        Scene::parse(&text).unwrap()
    }

    #[test]
    fn a_cell_stands_as_its_stack_and_an_ornament_hangs_a_ball_in_front() {
        let mut text = String::from(HEAD);
        text += "row ..s..\nrow .mlo.\nrow ..t..\nstack 2 1 mml\nstack 3 1 lml\n";
        let world = World::new(&Scene::parse(&text).unwrap(), 1);
        let column = |x: f32| {
            let mut blocks: Vec<_> = world
                .pieces
                .iter()
                .filter(|p| p.look == Look::Block && p.at[0] == x && p.at[1] == 0.0)
                .map(|p| (p.at[2], p.rgb))
                .collect();
            blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
            blocks
        };
        let (green, dark) = ([0, 0xff, 0], [0, 0xaa, 0]);
        // The middle row's leaf at the axis, and the ornament one column to its right.
        assert_eq!(column(0.0), vec![(-1.0, dark), (0.0, dark), (1.0, green)]);
        assert_eq!(column(1.0), vec![(-1.0, green), (0.0, dark), (1.0, green)]);
        let balls: Vec<_> = world
            .pieces
            .iter()
            .filter(|p| p.look == Look::Ball)
            .collect();
        assert_eq!(balls.len(), 1);
        assert_eq!(balls[0].rgb, [0xff, 0, 0]);
        assert!(
            balls[0].at[2] > 1.0,
            "the ball hangs in front of its front block"
        );
    }

    #[test]
    fn the_star_is_a_star_in_3d_and_its_cells_flat() {
        let world = World::new(&scene(&["..s..", ".lll.", "..t.."]), 1);
        let deep = world.pose(0.0, DONE);
        assert_eq!(deep.stars.len(), 1);
        assert!(deep.blocks.iter().all(|b| b.rgb != [0xff, 0xff, 0]));
        let flat = world.pose(1.0, DONE);
        assert!(flat.stars.is_empty());
        assert_eq!(
            flat.blocks
                .iter()
                .filter(|b| b.rgb == [0xff, 0xff, 0])
                .count(),
            1
        );
    }

    #[test]
    fn the_tree_and_the_ground_stop_the_snow() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow lllll\nrow ..t..\n";
        text += "flake 2.5 0 0 2000\nflake 0.5 1 0 2000\nflake 4.5 -0.5 1000 1000\n";
        let scene = Scene::parse(&text).unwrap();
        let world = World::new(&scene, 1);
        let mut snow = world.snowfall();
        let top = world
            .pieces
            .iter()
            .map(|p| p.bounds())
            .map(|(c, h)| c[1] + h[1])
            .fold(f32::MIN, f32::max);
        assert!(
            snow.in_air()
                .all(|f| f[1] > top && (f[1] - world.sky[1]).abs() < 1e-3),
            "they wait in the sky"
        );
        snow.settle();
        assert_eq!(snow.grain_count(), 3 * snow::GRAINS_PER_FLAKE);
        let blocks: Vec<_> = world
            .pieces
            .iter()
            .filter(|p| p.look == Look::Block && p.fold == Fold::Both)
            .collect();
        for g in snow.grains(1.0) {
            for b in &blocks {
                let (c, h) = b.bounds();
                assert!(
                    (0..3).any(|i| (g.at[i] - c[i]).abs() >= h[i]),
                    "{g:?} lies in a block at {c:?}"
                );
            }
        }
        assert!(snow.perched() > 0, "the middle flake lies on the leaves");
        let floor = -world.rows / 2.0 - ground(&scene);
        let lowest = snow.grains(1.0).map(|g| g.at[1]).fold(f32::MAX, f32::min);
        assert_eq!(
            lowest,
            floor + snow::GRAIN / 2.0,
            "the rest lie on the ground"
        );
    }

    /// How wide a crystal is: its farthest two cubes are opposite corners of its pattern.
    fn across(cubes: &[snow::Piece]) -> f32 {
        let far = cubes
            .iter()
            .flat_map(|a| {
                cubes.iter().map(move |b| {
                    (0..3)
                        .map(|i| (a.at[i] - b.at[i]).powi(2))
                        .sum::<f32>()
                        .sqrt()
                })
            })
            .fold(0.0, f32::max);
        far / 2f32.sqrt() + cubes[0].size
    }

    /// How wide a crystal looks on the canvas, in cells, as `scene-live.mjs` measures it: the
    /// farther its cubes' faces toward the viewer reach across or up the view.
    fn looks_across(cubes: &[snow::Piece]) -> f32 {
        let [across, up, _] = turn(YAW, PITCH);
        let span = |axis: Vec3| {
            let along = cubes
                .iter()
                .map(|p| (0..3).map(|a| p.at[a] * axis[a]).sum::<f32>());
            along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min)
        };
        span(across).max(span(up)) + cubes[0].size
    }

    #[test]
    fn a_flake_is_a_crystal_a_little_over_a_cell_across_and_its_grains_smaller() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow ..t..\nflake 0.5 0 0 2000\nflake 4.5 0 9000 2000\n";
        let world = World::new(&Scene::parse(&text).unwrap(), 1);
        let mut snow = world.snowfall();
        let mut tick = 0;
        let mut seen = Vec::new();
        while snow.grain_count() == 0 {
            tick += 1;
            snow.advance(tick);
            let falling: Vec<_> = snow.falling(0.0).collect();
            // What is drawn at a tick is where it was a tick before, half a second after it let go.
            if snow.seconds() < world.snow[0].lets_go + 0.5 + snow::TICK || snow.grain_count() > 0 {
                continue;
            }
            assert_eq!(
                falling.len(),
                snow::GRAINS_PER_FLAKE,
                "the second has not let go"
            );
            assert!(falling.iter().all(|p| p.size == snow::FLYING));
            seen.push(looks_across(&falling));
        }
        assert!(seen.len() > 5, "it fell a while, grown");
        seen.sort_by(f32::total_cmp);
        let median = seen[seen.len() / 2];
        assert!(
            (1.1..=1.45).contains(&median) && FLAKE == 1.0,
            "about 1.3 cells across on the canvas: {median}"
        );
        let mut posed = Posed::default();
        world.pose_snow(&snow, 0.0, &mut posed);
        assert_eq!(snow.in_air().count(), 1, "the second still waits");
        assert!(posed.blocks.iter().all(|b| b.size <= snow::GRAIN) && snow::GRAIN < FLAKE);
    }

    #[test]
    fn a_tap_lets_six_flakes_go_where_it_touched_and_they_settle() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lll.\nrow lllll\nrow ..t..\n";
        let world = World::new(&Scene::parse(&text).unwrap(), 1);
        let mut snow = world.snowfall();
        snow.settle();
        // In the 3D view and then flat, onto the snow the first taps left.
        for t in [0.0, 1.0] {
            let view = world.camera(t);
            let [_, _, eye] = turn(YAW * (1.0 - t), PITCH * (1.0 - t));
            // How far in front of the plane through the axis square to the view.
            let toward = |p: Vec3| eye[0] * p[0] + eye[2] * p[2];
            let over_tree = view.project([0.0, -1.0, 0.0]);
            let over_sky = [-0.8, 0.6];
            let top = world
                .pieces
                .iter()
                .map(|p| p.bounds())
                .map(|(c, h)| c[1] + h[1])
                .fold(f32::MIN, f32::max);
            for (n, tap) in [Some(over_tree), Some(over_sky), None]
                .into_iter()
                .enumerate()
            {
                let n = n as u64;
                let flakes = world.dropped(&snow, tap, t, n, snow.seconds());
                assert_eq!(flakes.len(), DROPS);
                for f in &flakes {
                    assert!(snow.clear(f.at), "buried at {:?}", f.at);
                    assert!(
                        (1..400).all(|d| snow
                            .clear(std::array::from_fn(|a| f.at[a] + 0.1 * d as f32 * eye[a]))),
                        "hidden"
                    );
                    assert!(f.from >= snow.seconds() && f.held == 0.0);
                    match tap {
                        Some(clip) => {
                            // It shows where the tap was, give or take the spot's spread.
                            let [x, y] = view.project(f.at);
                            let spread = DROP_SPREAD / 2.0 + 1e-3;
                            assert!(
                                (x - clip[0]).abs() <= spread * view.per_cell[0]
                                    && (y - clip[1]).abs() <= spread * view.per_cell[1]
                            );
                        }
                        None => assert!(f.at[1] > top, "above the top of the tree"),
                    }
                }
                if tap == Some(over_tree) {
                    assert!(
                        flakes.iter().all(|f| toward(f.at) > 0.3),
                        "just in front of the tree, not on its axis"
                    );
                }
                if tap == Some(over_sky) {
                    assert!(
                        flakes.iter().all(|f| toward(f.at).abs() < 1e-3),
                        "on the plane through the axis"
                    );
                }
                assert_eq!(
                    flakes,
                    world.dropped(&snow, tap, t, n, snow.seconds()),
                    "the same tap drops the same snow"
                );
                assert_ne!(
                    flakes,
                    world.dropped(&snow, tap, t, n + 1, snow.seconds()),
                    "the next tap other snow"
                );
                let (grains, perched) = (snow.grain_count(), snow.perched());
                for f in flakes {
                    assert!(snow.add(f));
                }
                assert!(!snow.stopped(), "it falls again");
                snow.settle();
                assert_eq!(snow.grain_count(), grains + DROPS * snow::GRAINS_PER_FLAKE);
                if tap.is_none() {
                    assert!(
                        snow.perched() > perched,
                        "some lands on the top of the tree"
                    );
                }
            }
        }
    }

    #[test]
    fn the_snow_is_falling_in_earnest_by_the_time_the_tree_stands() {
        for (name, text) in YEARS.iter().filter(|(name, _)| *name != "full") {
            for seed in [1, 7, 42] {
                let world = World::new(&Scene::parse(text).unwrap(), seed);
                let tl = world.timeline;
                let stands = tl.snowing(0.0) - tl.standing(0.0);
                let gone = world.snow.iter().filter(|f| f.lets_go <= stands).count();
                assert!(
                    gone * 5 >= world.snow.len(),
                    "{name}, seed {seed}: {gone} of {} let go by {stands} s",
                    world.snow.len()
                );
            }
        }
    }

    #[test]
    fn no_flake_meets_a_part_of_the_tree_before_it_is_whole() {
        let mut text = String::from(HEAD).replace("axis 2", "axis 4");
        text += "row ....s....\nrow ...lll...\nrow ..lllll..\nrow .lllllll.\nrow lllllllll\nrow ....t....\n";
        for n in 0..40 {
            text += &format!(
                "flake {} {} {} 3000\n",
                0.5 + (n % 9) as f32,
                (n % 5) as f32 / 2.5 - 0.8,
                n * 25
            );
        }
        let world = World::new(&Scene::parse(&text).unwrap(), 3);
        let waited = world
            .snow
            .iter()
            .enumerate()
            .filter(|(n, f)| f.lets_go > RELEASE_FROM + *n as f32 * 0.025 * RELEASE_PER + 1e-3)
            .count();
        assert!(waited > 0, "some wait for the tree");
        let mut snow = world.snowfall();
        let unfinished = |g: f32| {
            world
                .pieces
                .iter()
                .filter(|p| p.solid() && p.enter.whole() > g)
                .map(|p| p.bounds())
                .collect::<Vec<_>>()
        };
        let mut near = 0;
        for tick in 1..=(30.0 / snow::TICK) as u32 {
            snow.advance(tick);
            let open = unfinished(LIFT + tick as f32 * snow::TICK);
            for at in snow.in_air() {
                for (c, h) in &open {
                    let apart = (0..3)
                        .map(|a| (at[a] - c[a]).abs() - h[a] - snow::REACH)
                        .fold(f32::MIN, f32::max);
                    assert!(
                        apart > 0.0,
                        "a flake at {at:?} meets a piece at {c:?} still coming, at tick {tick}"
                    );
                }
            }
            near += snow.in_air().filter(|at| at[1] < world.rows / 2.0).count();
        }
        assert!(
            snow.stopped() && near > 0 && snow.perched() > 0,
            "the snow fell on the tree"
        );
    }

    #[test]
    fn the_trunk_reaches_below_wide_leaves() {
        let wide = scene(&[".....", "lllll", "..t.."]);
        assert!(ground(&wide) > 0.0);
        let trunk: Vec<_> = World::new(&wide, 1)
            .pieces
            .into_iter()
            .filter(|p| p.rgb == [0x88, 0x44, 0])
            .collect();
        assert!(trunk.iter().all(|p| p.below == ground(&wide)));
    }

    /// Two weeks: a green day that becomes the top leaf, one that becomes a leaf below, an empty day
    /// that becomes a flake and one that does not.
    fn year() -> World {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lml.\nrow ..t..\n";
        text += "day 0 5 l leaf 2 3\nday 0 6 e\nday 1 0 m leaf 2 4\nday 1 1 e\n";
        text += "flake 1 0.5 0 3000 3\n";
        World::new(&Scene::parse(&text).unwrap(), 1)
    }

    #[test]
    fn the_intro_opens_on_the_calendar_alone() {
        let world = year();
        let calendar = world.pose(1.0, 0.0);
        assert!(calendar.balls.is_empty() && calendar.stars.is_empty());
        // Every day, at its square's size; nothing else has grown yet.
        assert_eq!(calendar.blocks.len(), 4);
        assert!(calendar.blocks.iter().all(|b| b.size == world.square));
        let colours: Vec<_> = calendar.blocks.iter().map(|b| b.rgb).collect();
        for rgb in [[0, 0xff, 0], [0, 0xaa, 0], [0x33; 3]] {
            assert!(colours.contains(&rgb), "{rgb:?} in {colours:?}");
        }
    }

    #[test]
    fn the_sky_lies_as_high_on_the_view_as_the_app_asks() {
        let scene = Scene::parse(YEARS[1].1).unwrap();
        for top in [0.97, 1.4] {
            let world = World::under(&scene, 1, top);
            let view = world.camera(0.0);
            let highest = world
                .snow
                .iter()
                .map(|f| view.project(f.start)[1])
                .fold(f32::MIN, f32::max);
            assert!(
                highest <= top && highest > top - 0.1,
                "under {top}, the highest flake starts at {highest}"
            );
        }
    }

    /// Trees as the app shapes them, from `bun gpu/fixtures/make.ts`: nearly every day green, about
    /// two in five, and few.
    const YEARS: [(&str, &str); 3] = [
        ("full", include_str!("../fixtures/full.scene")),
        ("half", include_str!("../fixtures/half.scene")),
        ("sparse", include_str!("../fixtures/sparse.scene")),
    ];

    /// A press held a long while, swept to and fro across the tree and beside it: every flake
    /// lets go, as the deep snow bakes, and the snow on the ground never climbs into the tree.
    /// Debug builds, as `verify` runs the tests, hold it a twentieth as long.
    /// `cargo test --release a_long_held_press -- --nocapture` prints what it measured.
    #[test]
    fn a_long_held_press_snows_on_without_running_out_or_burying_the_tree() {
        // A year's snow lies as it fell: none of it is deep enough to melt.
        let years = if cfg!(debug_assertions) {
            1
        } else {
            YEARS.len()
        };
        for (name, text) in &YEARS[..years] {
            let mut snow = World::new(&Scene::parse(text).unwrap(), 1).snowfall();
            snow.settle();
            assert_eq!(snow.sank, 0, "{name}");
        }
        let world = World::new(&Scene::parse(YEARS[0].1).unwrap(), 1);
        let mut snow = world.snowfall();
        snow.settle();
        let flakes = if cfg!(debug_assertions) { 150 } else { 3000 };
        let start = snow.seconds();
        let (mut ticking, mut deepest) = (std::time::Duration::ZERO, 0);
        for k in 0..flakes {
            let x = (k as f32 * 0.02).sin() * 0.9;
            let from = snow.seconds();
            assert!(
                snow.add(world.drop(&snow, Some([x, 0.3]), 0.0, 0, k, from)),
                "flake {k} let go"
            );
            let to = ((start + (k + 1) as f32 * DROP_EVERY) / snow::TICK) as u32;
            let clock = std::time::Instant::now();
            snow.advance(to);
            ticking += clock.elapsed();
            if k % 25 == 0 {
                deepest = deepest.max(snow.ground_snow().0);
            }
        }
        snow.settle();
        let (ground, most) = snow.ground_snow();
        let clock = std::time::Instant::now();
        let mut posed = Posed::default();
        world.pose_snow(&snow, 0.5, &mut posed);
        let drawing = clock.elapsed();
        println!(
            "{flakes} flakes into a box of {:?} steps: {} grains, {} of them unbaked (at most {} at once), \
             {} on the tree; heaps sank a step {} times; the ground's snow stood {ground} steps at the \
             end, {deepest} at most, under the {most} it may; {:.2} ms a tick, {:.2} ms to pose a frame",
            snow.steps_in_box(),
            snow.grain_count(),
            snow.unbaked(),
            snow.most_grains,
            snow.perched(),
            snow.sank,
            ticking.as_secs_f64() * 1000.0 / f64::from(snow.seconds() / snow::TICK),
            drawing.as_secs_f64() * 1000.0,
        );
        if !cfg!(debug_assertions) {
            assert!(snow.unbaked() < snow.grain_count() / 2, "most of it bakes");
        }
        assert!(
            deepest <= usize::from(most) + 1,
            "the ground's snow stays under the tree"
        );
    }

    /// How the snow moved, followed piece by piece and frame by frame.
    #[derive(Debug, Default)]
    struct Motion {
        /// Ticks until the year's snow was down, and until the tapped snow was too.
        down: u32,
        ticks: u32,
        /// The farthest a crystal's cube, a grain, and a cube as it became a grain went in a frame.
        cube: f32,
        grain: f32,
        handed: f32,
        /// The moves of more than `JUMP` in a frame, the first few: what, when, how far.
        jumps: Vec<String>,
        jumped: usize,
        /// Crystals that came apart as they let go, before they were ever drawn.
        unseen: usize,
        /// The deepest any piece went into the tree or the ground, and how many times a piece went
        /// in more than `SUNK`.
        sunk: f32,
        sunken: usize,
        /// How far from anything that would hold it each crystal's nearest cube was as it came apart.
        gaps: Vec<f32>,
    }

    /// The frames drawn in a tick, as the share of the way to the next: a tick is a thirtieth of a
    /// second, and the screen draws sixty a second.
    const FRAMES: [f32; 2] = [0.0, 0.5];

    /// The most any piece may move in a frame. A crystal's middle falls at most `FASTEST`, 0.18 of a
    /// cell, in a tick, and a cube on it turns about it, under a tenth of a cell in a tick; a grain
    /// falls at most 4.5 cells a second, 0.15 in a tick. A sixtieth of a second's share of either
    /// stays under a sixth of a cell, ten cells a second. The bad moves this was written for went
    /// 0.7 to 7.8 cells.
    const JUMP: f32 = 1.0 / 6.0;

    /// The most a piece may reach into the tree or the ground: float rounding, a hundredth of a
    /// cell, a fifth of a pixel where a cell is fifteen.
    const SUNK: f32 = 0.01;

    /// The farthest a crystal may come apart from what holds it up: it closes in by halves to an
    /// eighth of its last tick's fall, a twenty-fifth of a cell, and the nearest of its turning cubes
    /// may stand a little off the step it reached.
    const GAP: f32 = 0.1;

    /// Runs the snow tick by tick until it stops, after `taps` taps on the tree once the year's
    /// snow is down, each where the canvas shows `clip`, and follows every piece drawn in every
    /// frame.
    fn follow(world: &World, taps: &[[f32; 2]]) -> Motion {
        use snow::Id;
        type Frame = std::collections::HashMap<Id, Vec3>;
        let mut snow = world.snowfall();
        let mut m = Motion::default();
        let mut tapped = taps.iter();
        let mut last: Frame = Default::default();
        for _ in 0..20_000 {
            if snow.stopped() {
                if m.down == 0 {
                    m.down = m.ticks;
                }
                let Some(&clip) = tapped.next() else { break };
                let n = taps.len() as u64;
                for f in world.dropped(&snow, Some(clip), 0.0, n, snow.seconds()) {
                    snow.add(f);
                }
            }
            m.ticks += 1;
            let landed = snow.landings.len();
            snow.advance(m.ticks);
            for (frame, &between) in FRAMES.iter().enumerate() {
                let now: std::collections::HashMap<Id, snow::Piece> =
                    snow.drawn(between).into_iter().collect();
                // A crystal's grains are its cubes: each goes on from the nearest of them a frame
                // before.
                let mut handed: std::collections::HashMap<usize, Vec3> = Default::default();
                if frame == 0 {
                    for (flake, grains) in snow.landings[landed..].iter().cloned() {
                        let cubes: Vec<Vec3> = last
                            .iter()
                            .filter(|(id, _)| matches!(id, Id::Cube(f, _) if *f == flake))
                            .map(|(_, &at)| at)
                            .collect();
                        if cubes.is_empty() {
                            m.unseen += 1;
                            continue;
                        }
                        for g in grains {
                            let at = now[&Id::Grain(g)].at;
                            handed.insert(
                                g,
                                cubes
                                    .iter()
                                    .copied()
                                    .min_by(|a, b| apart(*a, at).total_cmp(&apart(*b, at)))
                                    .unwrap(),
                            );
                        }
                    }
                }
                for (id, p) in &now {
                    let from = match (last.get(id), id) {
                        (Some(&was), _) => Some(was),
                        (None, Id::Grain(g)) => handed.get(g).copied(),
                        (None, Id::Cube(..)) => None,
                    };
                    if from == Some(p.at) {
                        continue;
                    }
                    let depth = snow.sunk(p);
                    m.sunk = m.sunk.max(depth);
                    m.sunken += usize::from(depth > SUNK);
                    let Some(from) = from else { continue };
                    let d = apart(from, p.at);
                    let (kind, worst) = match (last.contains_key(id), id) {
                        (true, Id::Cube(..)) => ("cube", &mut m.cube),
                        (true, Id::Grain(_)) => ("grain", &mut m.grain),
                        (false, _) => ("handed", &mut m.handed),
                    };
                    *worst = worst.max(d);
                    if d > JUMP {
                        m.jumped += 1;
                        if m.jumps.len() < 5 {
                            m.jumps.push(format!(
                                "{kind} {id:?} {d:.2} cells at tick {} from {from:.2?} to {:.2?}",
                                m.ticks, p.at
                            ));
                        }
                    }
                }
                last = now.into_iter().map(|(id, p)| (id, p.at)).collect();
            }
        }
        m.gaps = snow.gaps.clone();
        m
    }

    fn apart(a: Vec3, b: Vec3) -> f32 {
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
    }

    /// Criterion 22, measured on trees as the app shapes them, from several seeds, with taps on the
    /// tree and beside it once the year's snow is down. No piece moves farther in a frame than its
    /// fall explains, none goes into the tree, and no crystal comes apart short of what holds it.
    /// `cargo test --release snow_on_the_tree -- --nocapture` prints what it measured. A debug
    /// build, as `verify` runs the tests, is about a hundred times slower, so it follows only the
    /// nearly green year from one seed, its year's snow and its taps, in about five seconds.
    #[test]
    fn snow_on_the_tree_moves_on_smoothly_and_lands_where_it_touches() {
        let mut report = Vec::new();
        let mut total = Motion::default();
        let (years, seeds): (&[(&str, &str)], &[u64]) = if cfg!(debug_assertions) {
            (&YEARS[..1], &[1])
        } else {
            (&YEARS, &[1, 2, 3])
        };
        for &(name, text) in years {
            let scene = Scene::parse(text).unwrap();
            for &seed in seeds {
                let world = World::new(&scene, seed);
                let view = world.camera(0.0);
                let taps = [
                    view.project([0.0, 0.0, 0.0]),
                    view.project([-3.0, world.rows / 4.0, 0.0]),
                    view.project([4.0, -world.rows / 4.0, 0.0]),
                ];
                let m = follow(&world, &taps);
                let mut gaps = m.gaps.clone();
                gaps.sort_by(f32::total_cmp);
                let q = |f: f32| {
                    gaps.get(((gaps.len() as f32 - 1.0) * f) as usize)
                        .copied()
                        .unwrap_or(0.0)
                };
                report.push(format!(
                    "{name} seed {seed}: down in {:.1} s, {} ticks in all; farthest in a frame: cube {:.3}, grain {:.3}, cube to grain {:.3}; {} moves over {JUMP:.3}; \
                     deepest into the tree {:.3} ({} over {SUNK}); {} crystals came apart ({} unseen), short of what holds them: median {:.3}, 90th {:.3}, most {:.3}{}",
                    m.down as f32 * snow::TICK, m.ticks, m.cube, m.grain, m.handed, m.jumped, m.sunk, m.sunken, gaps.len(), m.unseen, q(0.5), q(0.9), q(1.0),
                    m.jumps.iter().map(|j| format!("\n    {j}")).collect::<String>(),
                ));
                total.jumped += m.jumped;
                total.unseen += m.unseen;
                total.sunken += m.sunken;
                total.gaps.extend(m.gaps);
            }
        }
        let widest = total.gaps.iter().copied().fold(0.0, f32::max);
        let report = report.join("\n");
        eprintln!("{report}");
        assert!(total.jumped == 0, "pieces jumped:\n{report}");
        assert!(
            total.unseen == 0,
            "crystals came apart before they were drawn:\n{report}"
        );
        assert!(total.sunken == 0, "pieces went into the tree:\n{report}");
        assert!(
            widest <= GAP,
            "crystals stopped short in the air:\n{report}"
        );
    }

    #[test]
    fn the_calendar_rises_whole_to_lie_across_the_top_of_the_view() {
        let world = year();
        let tiles = |s: f32| {
            let t = world.timeline.camera(s).unwrap_or(0.0);
            world
                .pose(t, s)
                .blocks
                .into_iter()
                .filter(|b| b.thick == TILE)
                .map(|b| b.at)
                .collect::<Vec<_>>()
        };
        let apart = |v: &[Vec3]| {
            v.iter()
                .flat_map(|a| {
                    v.iter()
                        .map(move |b| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt())
                })
                .collect::<Vec<_>>()
        };
        let calendar = tiles(0.0);
        assert_eq!(calendar.len(), 4, "every day's square");
        let start = HOLD;
        let mut heights = Vec::new();
        for k in 0..=20 {
            let s = start + LIFT * k as f32 / 20.0;
            let now = tiles(s);
            assert_eq!(now.len(), 4);
            for (a, b) in apart(&now).iter().zip(apart(&calendar)) {
                assert!((a - b).abs() < 1e-3, "as one board at {s}: {a} against {b}");
            }
            heights.push(
                world
                    .camera(world.timeline.camera(s).unwrap())
                    .project(now[0])[1],
            );
        }
        assert!(
            heights.windows(2).all(|w| w[1] >= w[0] - 1e-4),
            "it only rises on the canvas: {heights:?}"
        );
        let sky = tiles(start + LIFT);
        assert!(
            sky.iter().all(|p| (p[1] - sky[0][1]).abs() < 1e-3),
            "it lies level"
        );
        let view = world.camera(0.0);
        let top = world
            .pieces
            .iter()
            .map(|p| p.bounds())
            .map(|(c, h)| c[1] + h[1])
            .fold(f32::MIN, f32::max);
        let heights: Vec<f32> = sky.iter().map(|&p| view.project(p)[1]).collect();
        let highest = heights.iter().cloned().fold(f32::MIN, f32::max);
        assert!(
            highest < 1.0 && highest > 1.0 - 2.0 * SKY_TOP - view.per_cell[1] * world.square,
            "its far edge at the top: {heights:?}"
        );
        assert!(
            heights
                .iter()
                .all(|&y| y > view.project([0.0, top, 0.0])[1]),
            "above the tree: {heights:?}"
        );
    }

    #[test]
    fn green_days_fall_from_the_sky_lowest_first_and_empty_ones_let_go_there() {
        let world = year();
        // A day on its way down is a block between a tile and a cube; one falls at a time here.
        let falling = |s: f32| {
            let t = world.timeline.camera(s).unwrap_or(0.0);
            world
                .pose(t, s)
                .blocks
                .into_iter()
                .find(|b| b.thick > TILE && b.thick < 1.0)
        };
        let mut paths: Vec<Vec<Instance>> = Vec::new();
        let mut was = false;
        for k in 0..400 {
            let now = falling(HOLD + k as f32 * 0.01);
            if let Some(b) = now {
                if !was {
                    paths.push(Vec::new());
                }
                paths.last_mut().unwrap().push(b);
            }
            was = now.is_some();
        }
        assert_eq!(paths.len(), 2, "each green day falls once");
        // The top leaf's day is the lighter green, the one below the darker: the lower falls first.
        assert_eq!(
            paths.iter().map(|p| p[0].rgb).collect::<Vec<_>>(),
            [[0, 0xaa, 0], [0, 0xff, 0]]
        );
        for path in &paths {
            assert!(path.len() > 20, "over many frames");
            assert!(path[0].at[1] > world.sky[1] - 0.5, "from the sky");
            assert!(
                path.windows(2).all(|w| w[1].at[1] <= w[0].at[1] + 1e-4),
                "it only falls"
            );
        }
        let done = world.pose(0.0, DONE);
        assert!(
            done.blocks
                .iter()
                .any(|b| b.rgb == [0, 0xff, 0] && b.at == [0.0, -0.5, 0.0]),
            "the top leaf landed"
        );
        assert!(
            done.blocks
                .iter()
                .any(|b| b.rgb == [0, 0xaa, 0] && b.at == [0.0, -1.5, 0.0]),
            "the second leaf landed"
        );
        assert!(
            done.blocks.iter().all(|b| b.thick == 1.0),
            "the sky is gone"
        );

        // The empty day with a flake keeps its colour in the sky until just before it lets go, then
        // whitens; its square shrinks away as the snow takes it up, a crystal as wide, from there.
        let f = world.snow[0];
        let (at, rgb) = f.from.unwrap();
        let square = |snowing: f32| {
            let s = HOLD + LIFT + snowing;
            let t = world.timeline.camera(s).unwrap_or(0.0);
            let lifted = world.timeline.lifted(s);
            let at = world.tile(at, lifted, 1.0, rgb, t).at;
            world
                .pose(t, s)
                .blocks
                .into_iter()
                .find(|b| b.thick == TILE && b.at == at)
        };
        assert_eq!(square(f.lets_go - 2.0 * WHITEN).map(|b| b.rgb), Some(rgb));
        assert_eq!(square(f.lets_go).map(|b| b.rgb), Some([0xff; 3]));
        assert!(square(f.lets_go + CRACK).is_none());
        let tile = square(f.lets_go).unwrap();
        assert!(
            (0..3).all(|i| (tile.at[i] - f.start[i]).abs() < 1e-3),
            "it lets go where its square lies in the sky"
        );
        let mut snow = world.snowfall();
        snow.advance((f.lets_go / snow::TICK).ceil() as u32);
        let cubes: Vec<_> = snow.falling(1.0).collect();
        assert_eq!(cubes.len(), snow::GRAINS_PER_FLAKE);
        let grown = (snow.seconds() - f.lets_go) / 0.5;
        assert!(
            across(&cubes) < world.square * (1.0 + 2.0 * grown) + 1e-3,
            "it grows out of the square"
        );
        assert!(
            world
                .pose(0.0, DONE)
                .blocks
                .iter()
                .all(|b| b.rgb != [0x33; 3]),
            "the day without a flake faded"
        );
    }

    /// A day that becomes the leaf at the top, then one that becomes the ornament below it.
    fn decorated() -> World {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow ..l..\nrow .lol.\nrow ..t..\n";
        text += "day 0 5 l leaf 2 2\nday 0 6 m ornament 2 3\n";
        World::new(&Scene::parse(&text).unwrap(), 1)
    }

    #[test]
    fn the_biggest_day_pops_into_its_ball_in_place_while_the_rest_wait() {
        let world = decorated();
        let still = |s: f32| {
            let mut blocks: Vec<_> = world
                .pose(1.0, s)
                .blocks
                .into_iter()
                .filter(|b| b.rgb == [0, 0xff, 0])
                .map(|b| (b.at, b.size))
                .collect();
            blocks.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
            blocks
        };
        assert_eq!(still(HOLD - 0.01), still(HOLD + HIGHLIGHT - 0.01));
        assert!(world.pose(1.0, HOLD - 0.01).balls.is_empty());

        let ball = |s: f32| world.pose(1.0, s).balls[0];
        let square = world.square;
        let start = HOLD - world.timeline.popping(0, HOLD);
        let sizes: Vec<f32> = (1..60)
            .map(|i| ball(start + i as f32 * 0.01).size)
            .collect();
        let peak = sizes.iter().cloned().fold(0.0, f32::max);
        let settled = ball(HOLD + HIGHLIGHT - 0.01);
        assert!(
            (settled.size - POP * square).abs() < 0.03 * square,
            "{settled:?}"
        );
        assert!(peak > 1.15 * settled.size, "it overshoots: {peak}");
        assert_eq!(settled.boxed, 1.0, "a flat disc while the camera is flat");
        assert_eq!(settled.rgb, [0xff, 0, 0]);
        assert_eq!(
            [settled.at[0], settled.at[1]],
            [ball(start + 0.01).at[0], ball(start + 0.01).at[1]],
            "it pops where its day lies"
        );

        let done = world.pose(0.0, f32::INFINITY).balls[0];
        assert_eq!(
            (done.at[0], done.at[1], done.size),
            (0.0, -1.0, BALL),
            "it hangs on its cell"
        );
        assert_eq!(done.boxed, 0.0, "round once the camera has turned");
    }
}
