//! The tree as pieces in space, built once from the scene. Every cell but the star's stands as the
//! blocks its stack names, from behind the grid to in front of it; the data module turned each row
//! about the axis and shaded the blocks by the same light as the leaves.
//!
//! The pieces also know how they enter (`intro.rs`): an ornament day pops into its ball where it
//! lies in the calendar, then it and the other green days fly to their cells, everything else grows
//! in, and the days without a contribution whiten into snowflakes. Those hold their place on the
//! canvas while the camera turns, then fall on the tree through the snow (`snow.rs`), which the
//! tree and the ground stop.

use crate::intro::{self, Calendar, Timeline, ARC, FLIGHT, GROW, SPREAD, TURN_FROM};
use crate::scene::{Cell, Kind, Rgb, Scene, Spot};
use crate::snow::{self, Flake, Snowfall};
use crate::view::{ease_in_out_cubic, smoothstep, turn, Camera, Framing, Vec3, PITCH, YAW};

/// An ornament's ball is this many cells across, its centre this far in front of its cell's
/// front block.
const BALL: f32 = 1.2;
const BALL_OUT: f32 = 0.3;
/// The star's points reach this far beyond its cells, and it turns this far from the viewer.
const STAR_REACH: f32 = 0.7;
const STAR_FACING: f32 = YAW - 0.4;
/// How much trunk the 3D view shows below the lowest leaves, in cells.
const TRUNK_SHOWN: f32 = 2.5;
/// A snowflake is a crystal of cubes a little over a cell across, its cubes a little closer or
/// farther apart each. It falls in still air at its own speed between these, in cells a second. It
/// lands at most this far beyond the lowest branches, in front or behind, and the snow reaches
/// this far above the grid.
pub const FLAKE: f32 = 1.0;
const FLAKE_SIZES: (f32, f32) = (0.9, 1.15);
const TERMINAL: (f32, f32) = (3.5, 5.5);
const SNOW_BEYOND: f32 = 3.0;
const SNOW_ABOVE: f32 = 3.0;
/// Room for the snow to spread in depth beyond where it falls, so its heaps slope away before the
/// box's walls would cut them.
const SNOW_SPREAD: f32 = 5.0;
/// The snow holds at most this many flakes' grains, the year's and those taps drop.
pub const MOST_GRAINS: usize = 750 * snow::GRAINS_PER_FLAKE;
/// A tap drops this many flakes from just above the 3D view, over a spot this many cells across and
/// deep around where it lands, one after another this many seconds apart.
const DROPS: usize = 6;
const DROP_SPREAD: [f32; 2] = [1.6, 3.0];
const DROP_EVERY: f32 = 0.08;

/// Seconds into the gathering that each part of the tree starts to grow in. The trunk rises a
/// row at a time, depth fills from the front back as the camera turns, a block per `BEHIND`.
const TRUNK_FROM: f32 = 0.8;
const TRUNK_ROW: f32 = 0.12;
const FILL_FROM: f32 = TURN_FROM - 0.1;
const BEHIND: f32 = 0.04;
/// The star spins in over `STAR_OVER` from `STAR_FROM`.
const STAR_FROM: f32 = 1.9;
const STAR_OVER: f32 = 0.9;
/// A popped ball in the calendar is this many squares across and stands this far in front of them.
/// The square shrinks away beneath it over `SHRINK` while it turns from the day's green to its own
/// colour over `TINT`.
const POP: f32 = 1.6;
const POP_OUT: f32 = 0.5;
const SHRINK: f32 = 0.12;
const TINT: f32 = 0.15;
/// A day without a contribution whitens over `WHITEN` into its flake, those days within this share
/// of the time their flakes were given (up to 4 s). Each flake lets go after the tree stands, at
/// this share of its time, so the year's snow comes down over a few seconds, not all at once.
const WHITEN: f32 = 0.3;
const SNOW_HASTE: f32 = 0.3;
const SNOW_DELAY: f32 = 1.0;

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
    /// It is a green day's square, which leaves the calendar then and flies here.
    Fly { from: Vec3, rgb: Rgb, leave: f32 },
    /// It is the `nth` ornament day's ball, which pops from its square in the calendar during the
    /// highlight and leaves it like a `Fly`.
    Pop {
        from: Vec3,
        rgb: Rgb,
        nth: usize,
        leave: f32,
    },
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
}

#[derive(Default)]
pub struct Posed {
    pub blocks: Vec<Instance>,
    pub balls: Vec<Instance>,
    pub stars: Vec<Instance>,
}

/// A snowflake waits at `start` until it falls. One with a day whitens from the day's square in
/// the calendar and holds that place on the canvas while the camera turns: it waits at the point,
/// in front of the tree, that the 3D view shows there. One without falls in from above the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snowflake {
    from: Option<(Vec3, Rgb)>,
    start: Vec3,
    /// Seconds into the gathering it is white.
    white: f32,
    /// Seconds after the tree stands it lets go, its speed in still air and its size.
    falls: f32,
    terminal: f32,
    size: f32,
}

/// A day without a contribution that does not become snow: it fades from the calendar then.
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
    seed: u64,
}

impl World {
    pub fn new(scene: &Scene, seed: u64) -> World {
        let columns = scene.columns as f32;
        let rows = scene.rows as f32;
        let ground = ground(scene);
        let last_trunk = (0..scene.rows)
            .rev()
            .find(|&r| scene.row(r).iter().flatten().any(|c| c.kind == Kind::Trunk))
            .unwrap_or(0);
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
                let from = |z: i32| {
                    let first = match kind {
                        Kind::Trunk => TRUNK_FROM + TRUNK_ROW * (last_trunk - row) as f32,
                        _ => FILL_FROM,
                    };
                    first + BEHIND * (deep - z) as f32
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
                                from: FILL_FROM,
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
                                from: TRUNK_FROM,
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
                    from: STAR_FROM,
                    over: STAR_OVER,
                },
            });
        }

        let calendar = Calendar::new(columns, scene.weeks());
        let green = scene.days.iter().filter(|d| d.green()).count();
        let leave = |k: usize| SPREAD * k as f32 / green.saturating_sub(1).max(1) as f32;
        let mut leftovers = Vec::new();
        let mut becomes_snow = vec![false; scene.days.len()];
        for f in &scene.flakes {
            if let Some(d) = f.day {
                becomes_snow[d] = true;
            }
        }
        let (mut k, mut balls) = (0, 0);
        for (i, day) in scene.days.iter().enumerate() {
            let at = calendar.at(day.week, day.weekday);
            if let Some(home) = day.home {
                if let Some(p) = front[home.spot.row * scene.columns + home.spot.column] {
                    pieces[p].enter = if home.ornament {
                        balls += 1;
                        Enter::Pop {
                            from: at,
                            rgb: day.rgb,
                            nth: balls - 1,
                            leave: leave(k),
                        }
                    } else {
                        Enter::Fly {
                            from: at,
                            rgb: day.rgb,
                            leave: leave(k),
                        }
                    };
                }
                k += 1;
            } else if !becomes_snow[i] {
                leftovers.push(Leftover {
                    at,
                    rgb: day.rgb,
                    fade: 0.0,
                });
            }
        }

        // The snow lies in an ellipse as wide as the grid and as deep as the tree is wide.
        let half = columns / 2.0;
        let deep = widest(scene) as f32 + SNOW_BEYOND;
        let floor = -rows / 2.0 - ground;
        let places: Vec<[f32; 2]> = scene
            .flakes
            .iter()
            .map(|f| {
                let x = match f.day {
                    Some(d) => calendar.at(scene.days[d].week, scene.days[d].weekday)[0],
                    None => f.column - half,
                };
                [x, f.depth * deep * (1.0 - (x / half).powi(2)).max(0.0).sqrt()]
            })
            .collect();
        let framing = Framing::fit(
            columns,
            rows,
            pieces
                .iter()
                .filter(|p| p.fold != Fold::Flat)
                .map(Piece::bounds)
                .chain(places.iter().map(|&[x, z]| ([x, floor + FLAKE / 2.0, z], [FLAKE / 2.0; 3]))),
        );
        let depth = deep.ceil() + SNOW_SPREAD;
        // As wide as the 3D view, so snow that starts or blows anywhere in sight has room.
        let wider = (half / framing.zoom.max(0.5) - half).ceil() + 1.0;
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
            MOST_GRAINS,
            turn(YAW, PITCH),
        );
        stand(&pieces, &mut snowfall);
        let flat = Camera::at(framing, columns, rows, 1.0);
        let deep_view = Camera::at(framing, columns, rows, 0.0);
        let snow: Vec<Snowflake> = scene
            .flakes
            .iter()
            .zip(&places)
            .enumerate()
            .map(|(n, (f, &[x, z]))| {
                let from = f.day.map(|d| {
                    let day = &scene.days[d];
                    (calendar.at(day.week, day.weekday), day.rgb)
                });
                let start = match from {
                    // At its own depth if it touches nothing there, else the nearest such depth in
                    // front of it, else behind.
                    Some((at, _)) => {
                        let clip = flat.project(at);
                        let steps = 4 * snowfall.cells()[2] as i32;
                        (0..steps)
                            .map(|k| z + 0.5 * k as f32)
                            .chain((1..steps).map(|k| z - 0.5 * k as f32))
                            .map(|z| deep_view.unproject(clip, z))
                            .find(|&p| snowfall.free(p))
                            .unwrap_or([x, rows / 2.0 + 1.0, z])
                    }
                    None => [x, above_view(framing, rows, x, z), z],
                };
                Snowflake {
                    from,
                    start,
                    white: WHITEN + f.delay * SNOW_HASTE,
                    falls: f.delay * SNOW_DELAY,
                    terminal: between(TERMINAL, noise(seed, 2 * n as u64)),
                    size: between(FLAKE_SIZES, noise(seed, 2 * n as u64 + 1)),
                }
            })
            .collect();
        for f in &snow {
            snowfall.add(Flake {
                at: f.start,
                from: f.falls,
                terminal: f.terminal,
                // A day's flake lets go as wide as the day's square; the others from a speck.
                held: if f.from.is_some() { calendar.square / framing.zoom } else { 0.0 },
                size: f.size,
            });
        }
        World {
            columns,
            rows,
            pieces,
            snow,
            days: scene.days.len(),
            timeline: Timeline::new(balls),
            leftovers,
            square: calendar.square,
            snow_rgb: scene.snow,
            snowfall,
            framing,
            seed,
        }
    }

    /// The flakes the `n`th tap drops, `now` seconds into the snow: over the spot it touched on the
    /// 3D view at `clip`, or from the keyboard (None) over the middle of the tree, each from just
    /// above the view so it falls into sight above that spot.
    pub fn dropped(&self, clip: Option<[f32; 2]>, n: u64, now: f32) -> Vec<Flake> {
        let view = self.camera(0.0);
        let [x, _] = clip.unwrap_or_else(|| view.project([0.0, 0.0, 0.0]));
        (0..DROPS)
            .map(|k| {
                let draw = |i: u64| noise(self.seed, (1 << 32) + n * 64 + k as u64 * 8 + i);
                let z = (draw(0) - 0.5) * DROP_SPREAD[1];
                let spot = view.unproject([x, 0.0], z);
                let x = spot[0] + (draw(1) - 0.5) * DROP_SPREAD[0];
                Flake {
                    at: [x, above_view(self.framing, self.rows, x, z), z],
                    from: now + k as f32 * DROP_EVERY,
                    terminal: between(TERMINAL, draw(2)),
                    held: 0.0,
                    size: between(FLAKE_SIZES, draw(3)),
                }
            })
            .collect()
    }

    /// The snow as it is when the tree stands: the tree and the ground in its way, the year's flakes
    /// waiting to fall.
    pub fn snowfall(&self) -> Snowfall {
        self.snowfall.clone()
    }

    /// The snow's grains and the flakes still in the air, `between` (0 to 1) of the way to the
    /// snow's next tick.
    pub fn pose_snow(&self, snow: &Snowfall, between: f32, posed: &mut Posed) {
        posed.blocks.extend(snow.grains(between).chain(snow.falling(between)).map(|p| Instance {
            at: p.at,
            size: p.size,
            below: 0.0,
            spin: p.spin,
            boxed: 0.0,
            rgb: self.snow_rgb,
            tilt: p.tilt,
        }));
    }

    pub fn camera(&self, t: f32) -> Camera {
        Camera::at(self.framing, self.columns, self.rows, t)
    }

    /// Every piece with the camera at `t`, 0 the 3D view and 1 flat, `s` seconds into the intro.
    pub fn pose(&self, t: f32, s: f32) -> Posed {
        let g = self.timeline.gathering(s);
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
                spin: if p.look == Look::Star { STAR_FACING } else { 0.0 },
                boxed: t,
                rgb: p.rgb,
                tilt: [0.0; 2],
            };
            match p.enter {
                Enter::Grow { from, over } => {
                    let grown = intro::grown(g, from, over);
                    instance.size *= grown;
                    if p.look == Look::Star {
                        instance.spin -= std::f32::consts::TAU * (1.0 - grown);
                    }
                }
                Enter::Fly { from, rgb, leave } => {
                    let e = ease_in_out_cubic(((g - leave) / FLIGHT).clamp(0.0, 1.0));
                    if e < 1.0 {
                        instance.at = mix3(from, p.at, e);
                        instance.at[1] += ARC * (std::f32::consts::PI * e).sin();
                        instance.size = folded * (self.square + (p.size - self.square) * e);
                        instance.rgb = mix_rgb(rgb, p.rgb, e);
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
                        posed.blocks.push(Instance {
                            at: from,
                            size: self.square * left,
                            below: 0.0,
                            spin: 0.0,
                            boxed: t,
                            tilt: [0.0; 2],
                            rgb,
                        });
                    }
                    let e = ease_in_out_cubic(((g - leave) / FLIGHT).clamp(0.0, 1.0));
                    if e < 1.0 {
                        let popped = POP * self.square * intro::spring(since);
                        instance.at = mix3([from[0], from[1], POP_OUT], p.at, e);
                        instance.at[1] += ARC * (std::f32::consts::PI * e).sin();
                        instance.size = popped + (p.size - popped) * e;
                        instance.rgb = mix_rgb(rgb, p.rgb, smoothstep(0.0, TINT, since));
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
            let left = 1.0 - ease_in_out_cubic(((g - l.fade) / GROW).clamp(0.0, 1.0));
            if left > 0.0 {
                posed.blocks.push(Instance {
                    at: l.at,
                    size: self.square * left,
                    below: 0.0,
                    spin: 0.0,
                    boxed: t,
                    tilt: [0.0; 2],
                    rgb: l.rgb,
                });
            }
        }
        // An empty day's square whitens where it is and stays there on the canvas, the same size,
        // while the camera turns and until it lets go; then the snow draws it, a crystal as wide.
        let (flat, now) = (self.camera(1.0), self.camera(t));
        let zoom = self.framing.zoom + (1.0 - self.framing.zoom) * t;
        let standing = self.timeline.standing(s);
        for f in self.snow.iter().filter(|f| standing < f.falls) {
            let Some((from, rgb)) = f.from else {
                continue;
            };
            let w = ((g - f.white + WHITEN) / WHITEN).clamp(0.0, 1.0);
            posed.blocks.push(Instance {
                at: now.unproject(flat.project(from), f.start[2]),
                size: self.square / zoom,
                below: 0.0,
                spin: 0.0,
                boxed: t,
                rgb: mix_rgb(rgb, self.snow_rgb, w),
                tilt: [0.0; 2],
            });
        }
        posed
    }
}

/// Makes the tree solid to the snow: its blocks (the trunk's down to the ground), its balls and
/// its star.
fn stand(pieces: &[Piece], snow: &mut Snowfall) {
    for p in pieces {
        let [x, y, z] = p.at;
        match p.look {
            Look::Block if p.fold == Fold::Both => {
                let h = p.size / 2.0;
                snow.fill([x - h, y - h - p.below, z - h], [x + h, y + h, z + h], |_| true);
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

/// The height at which a flake at `x` across and `z` deep is just above the 3D view, so it falls in
/// from outside it; and above the grid.
fn above_view(framing: Framing, rows: f32, x: f32, z: f32) -> f32 {
    let r = turn(YAW, PITCH);
    let top = (rows / 2.0 / framing.zoom + 1.0 + framing.centre[1] - r[1][0] * x - r[1][2] * z) / r[1][1];
    top.max(rows / 2.0 + 1.0)
}

/// A number from 0 to 1 drawn from `seed` for the `n`th use.
fn noise(seed: u64, n: u64) -> f32 {
    let mut z = seed ^ n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

fn between((lo, hi): (f32, f32), at: f32) -> f32 {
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

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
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
        assert!(snow.in_air().all(|f| f[1] > world.rows / 2.0), "they wait above the grid");
        snow.settle();
        assert_eq!(snow.grain_count(), 3 * snow::GRAINS_PER_FLAKE);
        let blocks: Vec<_> = world.pieces.iter().filter(|p| p.look == Look::Block && p.fold == Fold::Both).collect();
        for g in snow.grains(1.0) {
            for b in &blocks {
                let (c, h) = b.bounds();
                assert!((0..3).any(|i| (g.at[i] - c[i]).abs() >= h[i]), "{g:?} lies in a block at {c:?}");
            }
        }
        assert!(snow.perched() > 0, "the middle flake lies on the leaves");
        let floor = -world.rows / 2.0 - ground(&scene);
        let lowest = snow.grains(1.0).map(|g| g.at[1]).fold(f32::MAX, f32::min);
        assert_eq!(lowest, floor + snow::GRAIN / 2.0, "the rest lie on the ground");
    }

    /// How wide a crystal is: its farthest two cubes are opposite corners of its pattern.
    fn across(cubes: &[snow::Piece]) -> f32 {
        let far = cubes
            .iter()
            .flat_map(|a| cubes.iter().map(move |b| (0..3).map(|i| (a.at[i] - b.at[i]).powi(2)).sum::<f32>().sqrt()))
            .fold(0.0, f32::max);
        far / 2f32.sqrt() + cubes[0].size
    }

    #[test]
    fn a_flake_is_a_crystal_a_little_over_a_cell_across_and_its_grains_smaller() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow ..t..\nflake 0.5 0 0 2000\nflake 4.5 0 9000 2000\n";
        let world = World::new(&Scene::parse(&text).unwrap(), 1);
        let mut snow = world.snowfall();
        let mut tick = 0;
        let mut seen = 0;
        while snow.grain_count() == 0 {
            tick += 1;
            snow.advance(tick);
            let falling: Vec<_> = snow.falling(0.0).collect();
            if tick as f32 * snow::TICK < 0.5 || snow.grain_count() > 0 {
                continue;
            }
            assert_eq!(falling.len(), snow::GRAINS_PER_FLAKE, "the second has not let go");
            assert!(falling.iter().all(|p| p.size == snow::FLYING));
            let across = across(&falling);
            assert!((1.3..1.9).contains(&across) && FLAKE == 1.0, "a little over a cell: {across}");
            seen += 1;
        }
        assert!(seen > 5, "it fell a while, grown");
        let mut posed = Posed::default();
        world.pose_snow(&snow, 0.0, &mut posed);
        assert_eq!(snow.in_air().count(), 1, "the second still waits");
        assert!(posed.blocks.iter().all(|b| b.size <= snow::GRAIN) && snow::GRAIN < FLAKE);
    }

    #[test]
    fn a_tap_drops_six_flakes_from_above_the_spot_and_they_settle_on_the_tree() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lll.\nrow lllll\nrow ..t..\n";
        let world = World::new(&Scene::parse(&text).unwrap(), 1);
        let mut snow = world.snowfall();
        snow.settle();
        let view = world.camera(0.0);
        let over = view.project([0.0, 0.0, 0.0]);
        for (n, tap) in [Some(over), None].into_iter().enumerate() {
            let flakes = world.dropped(tap, n as u64, snow.seconds());
            assert_eq!(flakes.len(), DROPS);
            for f in &flakes {
                let [x, y] = view.project(f.at);
                assert!(y > 1.0, "it starts above the view: {y}");
                assert!((x - over[0]).abs() < 0.3, "over the spot: {x} against {}", over[0]);
                assert!(f.from >= snow.seconds());
            }
            assert_eq!(flakes, world.dropped(tap, n as u64, snow.seconds()), "the same tap drops the same snow");
            assert_ne!(flakes, world.dropped(tap, n as u64 + 1, snow.seconds()), "the next tap other snow");
            let (grains, perched) = (snow.grain_count(), snow.perched());
            for f in flakes {
                assert!(snow.add(f));
            }
            assert!(!snow.stopped(), "it falls again");
            snow.settle();
            assert_eq!(snow.grain_count(), grains + DROPS * snow::GRAINS_PER_FLAKE);
            assert!(snow.perched() > perched, "some lands on the tree");
        }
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
    fn green_days_fly_home_and_empty_ones_turn_to_snow() {
        let world = year();
        let home = [2.5 - 2.5, 3.0 - 3.0 - 0.5, 0.0];
        let leaf = |s: f32| {
            world
                .pose(1.0, s)
                .blocks
                .into_iter()
                .find(|b| b.rgb[1] > 0x80 && b.rgb[0] == 0)
                .map(|b| b.at)
        };
        let start = leaf(0.0).unwrap();
        let middle = leaf(HOLD + FLIGHT / 2.0).unwrap();
        assert!(middle != start && middle != home);
        assert_eq!(leaf(DONE), Some(home));
        let done = world.pose(0.0, DONE);
        assert!(
            done.blocks
                .iter()
                .any(|b| b.rgb == [0, 0xaa, 0] && b.at == [0.0, -1.5, 0.0]),
            "the second day landed on its leaf"
        );
        assert!(
            done.blocks.iter().all(|b| b.rgb != [0x33; 3]),
            "the empty day without a flake faded"
        );
        // The empty day with a flake whitens where it lies, a day's square, and holds that place
        // and size on the canvas while the camera turns, so it never rises there.
        let flat = world.camera(1.0);
        let day = world.snow[0].from.unwrap().0;
        let mut seen = 0;
        let mut last = None;
        for k in 0..=100 {
            let s = HOLD + WHITEN + k as f32 * 0.03;
            let t = world.timeline.camera(s).unwrap_or(0.0);
            let white: Vec<_> = world.pose(t, s).blocks.into_iter().filter(|b| b.rgb == [0xff; 3]).collect();
            if world.timeline.standing(s) >= 0.0 {
                assert!(white.is_empty(), "the snow draws it once the tree stands");
                continue;
            }
            assert_eq!(white.len(), 1);
            let zoom = world.framing.zoom + (1.0 - world.framing.zoom) * t;
            assert!((white[0].size * zoom - world.square).abs() < 1e-4, "as wide on the canvas as a day");
            let [x, y] = world.camera(t).project(white[0].at);
            let [x0, y0] = flat.project(day);
            assert!((x - x0).abs() < 1e-4 && (y - y0).abs() < 1e-4, "at {s} s it shows at {x}, {y}, not {x0}, {y0}");
            seen += 1;
            last = Some((t, white[0]));
        }
        assert!(seen > 50);
        assert_eq!(world.pose(0.0, DONE).blocks.iter().filter(|b| b.rgb == [0xff; 3]).count(), 0);
        // The snow takes it up as a crystal as wide as that block, where it was.
        let (t, held) = last.unwrap();
        assert!(t < 1e-3);
        let snow = world.snowfall();
        assert_eq!(snow.in_air().next().unwrap(), world.snow[0].start, "where the snow takes it up");
        assert!((0..3).all(|i| (held.at[i] - world.snow[0].start[i]).abs() < 1e-3));
        let cubes: Vec<_> = snow.falling(0.0).collect();
        assert_eq!(cubes.len(), snow::GRAINS_PER_FLAKE);
        // As wide as the block, or whole if the block is wider (this small grid is drawn large).
        let whole = cubes[0].size >= snow::FLYING - 1e-6;
        assert!((across(&cubes) - held.size).abs() < 1e-3 || whole && across(&cubes) < held.size, "{} against {}", across(&cubes), held.size);
        let mid = (0..3).map(|i| cubes.iter().map(|c| c.at[i]).sum::<f32>() / cubes.len() as f32);
        assert!(mid.zip(held.at).all(|(m, h)| (m - h).abs() < 0.2 * held.size));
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
