//! The tree as pieces in space, built once from the scene. Every cell but the star's stands as the
//! blocks its stack names, from behind the grid to in front of it; the data module turned each row
//! about the axis and shaded the blocks by the same light as the leaves.
//!
//! The pieces also know how they enter (`intro.rs`). The calendar is one board of thin tiles, each
//! day's laid down on a soft spring; a green day pops on its square, then an ornament day pops into
//! its ball where it lies. Then the board rises whole overhead as the camera turns, to lie level
//! across the top of the 3D view as the sky; in the flat view it slides up face on to lie under the
//! bar. The green days drop from it to their cells, the lowest rows first, and the rest of the tree
//! grows in around them. The days without a contribution stay in the sky and let go one by one,
//! each a crystal of snow that falls through the snow (`snow.rs`), which the tree and the ground
//! stop. The ground (`terrain.rs`) covers the snow's footprint, no more and no less, and rises in
//! ripples from the trunk's foot as the tree gathers. Before GitHub has answered, the world is the
//! calendar alone (`World::waiting`).

use std::f32::consts::FRAC_PI_2;

use crate::intro::{self, wave, Calendar, Pixels, Timeline, FALL, GROW, LIFT, SPREAD, STAGGER};
use crate::lights::Lights;
use crate::scene::{Cell, Kind, Rgb, Scene, Spot};
use crate::snow::{self, Flake, Snowfall};
use crate::terrain::{self, Terrain};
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
/// A tap lets this many flakes go where it touched, a little apart across a spot this many of the
/// snow's units wide (a crystal's width), one after another this many seconds apart; a press held
/// lets one more go as often for as long as it is held. From the keyboard they start this many
/// cells above the top of the tree.
pub const DROPS: usize = 6;
const DROP_SPREAD: f32 = 1.2;
pub const DROP_EVERY: f32 = 0.08;
const DROP_ABOVE: f32 = 1.5;
/// The finest the snow's grid gets, and the most steps its box may hold.
const MOST_SPLIT: usize = 9;
const MOST_STEPS: f32 = 10.5e6;

/// Seconds into the gathering that the trunk starts to rise, a row at a time: as the sky comes to
/// rest, so it stands by the time the first green days land. The blocks behind a cell's front grow
/// in once it has landed, from the front back, a block per `BEHIND`.
const TRUNK_FROM: f32 = LIFT - 0.2;
const TRUNK_ROW: f32 = 0.08;
const BEHIND: f32 = 0.04;
/// The ground rises a column at a time, each over `GROW`, from the trunk's foot outward over
/// `RIPPLE`, whole as the trunk starts to rise.
const RIPPLE: f32 = 0.4;
const GROUND_FROM: f32 = TRUNK_FROM - GROW - RIPPLE;
/// The star spins in over `STAR_OVER`, from this long before the last green day lands.
const STAR_EARLY: f32 = 0.2;
const STAR_OVER: f32 = 0.9;
/// A popped ball in the calendar is this many squares across and stands this far in front of them.
/// It grows over `BURST` and kicks out to `1 + BALL_KICK` times that, while the square shrinks away
/// beneath it over `SHRINK` and it turns from the day's green to its own colour over `TINT`.
const POP: f32 = 1.6;
const POP_OUT: f32 = 0.5;
const BURST: f32 = 0.06;
const BALL_KICK: f32 = 0.6;
const SHRINK: f32 = 0.12;
const TINT: f32 = 0.15;
/// A green day pops from its blank square: it kicks out to `1 + SWELL` times its size and flashes up
/// to `BRIGHTEN` of the way to white, and in the 3D view up by `JUMP` squares toward the top of the
/// view and from a tile to a whole block, and comes back. It stands in front of the squares round
/// it, by as much of a square as it has kicked out.
const SWELL: f32 = 0.8;
const JUMP: f32 = 1.2;
const BRIGHTEN: f32 = 0.5;
/// A calendar square is a tile this thick, as a share of its side, so the sky lies thin.
const TILE: f32 = 0.25;
/// While it waits for GitHub, the world is as many cells across and down as a tree might be: the
/// calendar lies the same on the canvas whatever the tree.
const WAITING: [f32; 2] = [40.0, 55.0];
/// In the tests, the sky's far edge lies this far below the top of the 3D view, in clip units.
#[cfg(test)]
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

/// The flat view draws a block of the tree inset by this share of its side at each edge, a thin gap
/// between cells, and rounds its corners by `RADIUS` of its side. A day's square in the calendar is
/// drawn that much larger (`World::tile`), so it keeps GitHub's own gap, and its corners a fifth of
/// its side.
pub const INSET: f32 = 1.0 / 24.0;
pub const RADIUS: f32 = 0.2 * (1.0 - 2.0 * INSET);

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
    /// It is the year's `green`th green day's square, `wave` of the way along the year, which pops on
    /// its blank square, rises with the calendar into the sky, leaves it then and lands here `FALL`
    /// later.
    Fall {
        from: Vec3,
        rgb: Rgb,
        wave: f32,
        green: usize,
        leave: f32,
    },
    /// It is an ornament day's ball, the year's `order`th, which pops from its square in the
    /// calendar during the highlight, rises with it and falls like a `Fall`, rounding as it comes.
    Pop {
        from: Vec3,
        rgb: Rgb,
        wave: f32,
        green: usize,
        order: usize,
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

    /// Whether any of it lies nearer the point than `r` in the 3D view.
    pub(crate) fn touches(&self, p: Vec3, r: f32) -> bool {
        let d: Vec3 = std::array::from_fn(|a| p[a] - self.at[a]);
        match self.look {
            Look::Ball => d.iter().map(|v| v * v).sum::<f32>() < (self.size / 2.0 + r).powi(2),
            Look::Star => {
                let reach = self.size;
                let (sy, cy) = STAR_FACING.sin_cos();
                // Its middle and the six points `r` away along the axes.
                let around = [
                    [0.0; 3],
                    [r, 0.0, 0.0],
                    [-r, 0.0, 0.0],
                    [0.0, r, 0.0],
                    [0.0, -r, 0.0],
                    [0.0, 0.0, r],
                    [0.0, 0.0, -r],
                ];
                around.iter().any(|o| {
                    let [dx, dy, dz] = [d[0] + o[0], d[1] + o[1], d[2] + o[2]];
                    let (across, deep) = (cy * dx - sy * dz, sy * dx + cy * dz);
                    deep.abs() <= STAR_THICK * reach && in_star(across / reach, dy / reach)
                })
            }
            Look::Block => {
                let (c, h) = self.bounds();
                (0..3)
                    .map(|a| ((p[a] - c[a]).abs() - h[a]).max(0.0).powi(2))
                    .sum::<f32>()
                    < r * r
            }
        }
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
    pub lights: Vec<Instance>,
}

/// A snowflake lets go from the sky at `start`, `lets_go` seconds on the snow's clock: from its
/// empty day's square, or from the sky alone for a flake without one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snowflake {
    from: Option<(Vec3, Rgb, f32)>,
    pub(crate) start: Vec3,
    lets_go: f32,
    terminal: f32,
    size: f32,
    drift: [f32; 2],
}

/// A day without a contribution that does not become snow: it fades from the sky then, on the
/// snow's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leftover {
    at: Vec3,
    rgb: Rgb,
    wave: f32,
    fade: f32,
}

pub struct World {
    pub columns: f32,
    pub rows: f32,
    pub pieces: Vec<Piece>,
    /// The string of lights round the tree, which comes on once the tree stands.
    pub lights: Lights,
    /// The ground under the snow's footprint; none for the calendar alone.
    ground: Option<Terrain>,
    pub snow: Vec<Snowflake>,
    pub days: usize,
    pub timeline: Timeline,
    /// Whether it is the calendar alone, waiting for GitHub.
    pub waiting: bool,
    leftovers: Vec<Leftover>,
    pub(crate) square: f32,
    /// The calendar's first square's top left corner, from the grid's centre in cells, up positive.
    pub corner: [f32; 2],
    /// A day's square before its contributions show.
    blank: Rgb,
    pub snow_rgb: Rgb,
    /// The snow with the tree and the ground in its way and the year's flakes waiting.
    snowfall: Snowfall,
    pub framing: Framing,
    /// The middle of the calendar once it lies in the sky, and once it has slid up in the flat view.
    sky: Vec3,
    flat_sky: Vec3,
    seed: u64,
}

/// The calendar's turn `lifted` (0 to 1) of the way into the sky: turned with the camera and tipped
/// back, its far edge first, to lie level; as the shader's spin and tilt. In the flat view (`view`
/// 1) it stays face on.
fn board_turn(lifted: f32, view: f32) -> (f32, [f32; 2]) {
    let deep = lifted * (1.0 - view);
    let spin = YAW * deep;
    (spin, [-spin, -FRAC_PI_2 * deep])
}

impl World {
    #[cfg(test)]
    pub fn new(scene: &Scene, seed: u64) -> World {
        World::under(scene, seed, 1.0 - SKY_TOP)
    }

    /// The world with the sky's far edge as high on the 3D view as `sky_top`, in its clip units;
    /// the calendar alone for a scene without a tree.
    #[cfg(test)]
    pub fn under(scene: &Scene, seed: u64, sky_top: f32) -> World {
        World::laid(scene, seed, sky_top, None)
    }

    /// The world as `under` makes it, its calendar on the whole pixels of a canvas where the grid
    /// lies in `pixels`.
    pub fn laid(scene: &Scene, seed: u64, sky_top: f32, pixels: Option<Pixels>) -> World {
        if scene.waiting() {
            return World::waiting(scene, seed, pixels);
        }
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

        let calendar = Calendar::new(columns, scene.weeks(), pixels);
        let weeks = scene.weeks();
        let mut leftovers = Vec::new();
        let mut becomes_snow = vec![false; scene.days.len()];
        for f in &scene.flakes {
            if let Some(d) = f.day {
                becomes_snow[d] = true;
            }
        }
        let (mut greens, mut balls) = (0, 0);
        for (i, day) in scene.days.iter().enumerate() {
            let at = calendar.at(day.week, day.weekday);
            let wave = wave(day.week, day.weekday, weeks);
            if let Some(home) = day.home {
                if let Some(p) = front[home.spot.row * scene.columns + home.spot.column] {
                    let leave = leave(home.spot);
                    let green = greens;
                    greens += 1;
                    pieces[p].enter = if home.ornament {
                        balls += 1;
                        Enter::Pop {
                            from: at,
                            rgb: day.rgb,
                            wave,
                            green,
                            order: balls - 1,
                            leave,
                        }
                    } else {
                        Enter::Fall {
                            from: at,
                            rgb: day.rgb,
                            wave,
                            green,
                            leave,
                        }
                    };
                }
            } else if !becomes_snow[i] {
                leftovers.push(Leftover {
                    at,
                    rgb: day.rgb,
                    wave,
                    fade: RELEASE_FROM + 4.0 * RELEASE_PER * noise(seed, (3 << 32) + i as u64),
                });
            }
        }
        let gather = pieces.iter().map(|p| p.enter.whole()).fold(LIFT, f32::max);
        let lights = Lights::wound(scene, &pieces);

        // The calendar lies in the sky turned square to the view, so the snow falls from a band
        // across it; the snow's box reaches under all of it.
        let half = columns / 2.0;
        let edge = calendar.half();
        let (spin, tilt) = board_turn(1.0, 0.0);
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
        let cells = [
            scene.columns + 2 * wider as usize,
            (rows + ground + SNOW_ABOVE).ceil() as usize,
            2 * depth as usize + 1,
        ];
        let corner = [-half - wider, -depth - 0.5];
        let mut snowfall = Snowfall::with_split(
            [corner[0], floor, corner[1]],
            cells,
            split(scene.columns, cells),
            seed,
            snow::SNOW,
            snow::AIR,
            usize::MAX,
            turn(YAW, PITCH),
        );
        // The ground covers the snow's footprint, level under the crown, and no column hides what
        // of the tree stands low.
        let standing: Vec<(Vec3, Vec3)> = pieces
            .iter()
            .filter(|p| p.solid())
            .map(Piece::bounds)
            .collect();
        let crown = standing
            .iter()
            .map(|(c, h)| (c[0].abs() + h[0]).hypot(c[2].abs() + h[2]))
            .fold(0.0, f32::max);
        let low: Vec<(Vec3, Vec3)> = standing
            .into_iter()
            .filter(|(c, h)| c[1] - h[1] < floor + f32::from(terrain::HIGHEST))
            .collect();
        let terrain = Terrain::raised(
            corner,
            [cells[0], cells[2]],
            floor,
            seed,
            crown,
            |at| terrain::in_sight(at, floor, &low),
            &scene.ground,
            scene.earth,
        );
        snowfall.raise(|x, z| terrain.height(x, z));
        stand(&pieces, &mut snowfall);
        snowfall.keep_off_the_tree();

        // The sky's height puts its far edge at `sky_top` on the 3D view.
        let view = Camera::at(framing, columns, rows, 0.0);
        let far = turning(spin, tilt, [0.0, edge[1], 0.0]);
        let clip = |h: f32| view.project([far[0], h + far[1], far[2]])[1];
        let sky = [0.0, (sky_top - clip(0.0)) / (clip(1.0) - clip(0.0)), 0.0];
        // Face on, the flat view shows the grid as the grid's clip units: the top of the calendar
        // lies as high.
        let flat_sky = [0.0, sky_top * rows / 2.0 - edge[1], 0.0];
        let in_sky = |p: Vec3| {
            let q = turning(spin, tilt, p);
            [sky[0] + q[0], sky[1] + q[1], sky[2] + q[2]]
        };

        // The sky lies in a band over the tree, square to the view. Each of the year's flakes
        // drifts toward the viewer or away as it falls, as far as its depth (-1 to 1) says of the
        // way to the back or front of the snow's box, which the 3D view shows only as falling a
        // little slower or faster and the flat one not at all: the year's snow lands all over the
        // ground out to its edges, not in a band under the sky. Gravity and the drag bring a
        // flake's fall and its drift up to speed alike, so it drifts as far, against how far it
        // falls, as its drift is against its speed falling.
        let toward = {
            let [_, _, eye] = turn(YAW, PITCH);
            let level = eye[0].hypot(eye[2]);
            [eye[0] / level, eye[2] / level]
        };
        let (lo, hi) = (
            snowfall.inside([f32::MIN; 3]),
            snowfall.inside([f32::MAX; 3]),
        );
        let drift = |start: Vec3, terminal: f32, depth: f32| -> [f32; 2] {
            let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
            for (a, w) in [(0, 0), (2, 1)] {
                let (d0, d1) = (
                    (lo[a] - start[a]) / toward[w],
                    (hi[a] - start[a]) / toward[w],
                );
                near = near.max(d0.min(d1));
                far = far.min(d0.max(d1));
            }
            let off = if depth < 0.0 {
                -depth * near
            } else {
                depth * far
            };
            let land = [start[0] + off * toward[0], start[2] + off * toward[1]];
            let fall = start[1] - floor - terrain.height(land[0], land[1]);
            let speed = terminal * off / fall.max(1.0);
            [speed * toward[0], speed * toward[1]]
        };
        let snow: Vec<Snowflake> = scene
            .flakes
            .iter()
            .enumerate()
            .map(|(n, f)| {
                let from = f.day.map(|d| {
                    let day = &scene.days[d];
                    (
                        calendar.at(day.week, day.weekday),
                        day.rgb,
                        wave(day.week, day.weekday, weeks),
                    )
                });
                let start = match from {
                    Some((at, ..)) => in_sky(at),
                    None => in_sky([
                        (f.column - half).clamp(-edge[0], edge[0]),
                        f.depth * edge[1],
                        0.0,
                    ]),
                };
                let start = snowfall.inside(start);
                let terminal = between(TERMINAL, noise(seed, 2 * n as u64));
                let drift = drift(start, terminal, f.depth.clamp(-1.0, 1.0));
                Snowflake {
                    from,
                    start,
                    lets_go: (RELEASE_FROM + f.delay * RELEASE_PER).max(ready(
                        &pieces,
                        start,
                        terminal,
                        drift[0].hypot(drift[1]),
                        snowfall.unit(),
                    )),
                    terminal,
                    size: between(FLAKE_SIZES, noise(seed, 2 * n as u64 + 1)),
                    drift,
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
                drift: f.drift,
            });
        }
        World {
            columns,
            rows,
            pieces,
            lights,
            ground: Some(terrain),
            snow,
            days: scene.days.len(),
            waiting: false,
            timeline: Timeline::new(greens, balls, gather),
            leftovers,
            square: calendar.square,
            corner: calendar.corner(),
            blank: scene.blank,
            snow_rgb: scene.snow,
            snowfall,
            framing,
            sky,
            flat_sky,
            seed,
        }
    }

    /// The calendar alone, laid down while the scene waits for GitHub: every day blank, in a world
    /// with no tree and no snow, seen flat.
    fn waiting(scene: &Scene, seed: u64, pixels: Option<Pixels>) -> World {
        let [columns, rows] = WAITING;
        let weeks = scene.weeks();
        let calendar = Calendar::new(columns, weeks, pixels);
        World {
            columns,
            rows,
            pieces: Vec::new(),
            lights: Lights::default(),
            ground: None,
            snow: Vec::new(),
            days: scene.days.len(),
            waiting: true,
            timeline: {
                let mut timeline = Timeline::new(0, 0, LIFT);
                timeline.answer(f32::INFINITY);
                timeline
            },
            leftovers: scene
                .days
                .iter()
                .map(|d| Leftover {
                    at: calendar.at(d.week, d.weekday),
                    rgb: scene.blank,
                    wave: wave(d.week, d.weekday, weeks),
                    fade: f32::INFINITY,
                })
                .collect(),
            square: calendar.square,
            corner: calendar.corner(),
            blank: scene.blank,
            snow_rgb: scene.snow,
            snowfall: Snowfall::new(
                [0.0; 3],
                [1; 3],
                seed,
                snow::SNOW,
                snow::AIR,
                0,
                turn(YAW, PITCH),
            ),
            framing: Framing {
                centre: [0.0; 2],
                zoom: 1.0,
            },
            sky: [0.0; 3],
            flat_sky: [0.0; 3],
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
        let spread = DROP_SPREAD * snow.unit();
        let (u, v) = ((draw(0) - 0.5) * spread, (draw(1) - 0.5) * spread);
        let at: Vec3 =
            std::array::from_fn(|a| spot[a] + u * across[a] + if a == 1 { v } else { 0.0 });
        // From well toward the eye back to the plane, the last place clear of everything: a unit
        // of the snow at a time, then a tenth. What a flake must keep clear of is wider than that
        // unit every way, so the long steps step over none of it.
        let toward = |d: f32| -> Vec3 { std::array::from_fn(|a| at[a] + d * eye[a]) };
        let unit = snow.unit();
        let reach = 4.0 * self.columns.max(self.rows);
        let mut d = reach;
        while d > unit && snow.clear(toward(d - unit)) {
            d -= unit;
        }
        while d > 0.0 && snow.clear(toward(d - 0.1 * unit)) {
            d -= 0.1 * unit;
        }
        let at = if d <= 0.0 { at } else { toward(d) };
        // A press on the ground's cut edge, or on its edge toward the view, stops short of the
        // box's sides there: back along the line of sight to within them, then up to where it is
        // clear, on top of the column it touched.
        let (_, hi) = (snow.inside([f32::MIN; 3]), snow.inside([f32::MAX; 3]));
        let past = [0, 2]
            .into_iter()
            .filter(|&a| eye[a] > 1e-3)
            .map(|a| (at[a] - hi[a]) / eye[a])
            .fold(0.0, f32::max);
        let mut at = snow.inside(std::array::from_fn(|a| at[a] - past * eye[a]));
        let top = self.rows / 2.0 + SNOW_ABOVE;
        while !snow.clear(at) && at[1] < top {
            at[1] += 0.1 * unit;
        }
        Flake {
            at,
            from,
            terminal: between(TERMINAL, draw(2)),
            held: 0.0,
            size: between(FLAKE_SIZES, draw(3)),
            drift: [0.0; 2],
        }
    }

    /// The snow as it is when the sky lies still: the tree and the ground in its way, the year's
    /// flakes waiting to let go.
    pub fn snowfall(&self) -> Snowfall {
        self.snowfall.clone()
    }

    /// The snow's grains and the crystals still in the air, `between` (0 to 1) of the way to the
    /// snow's next tick, with the camera at `t` (0 the 3D view, 1 flat). The flat trunk ends at the
    /// grid's bottom edge, above the floor it stands on in 3D, and the ground comes up there with
    /// its foot as the view turns, the snow on it with it: a grain by how near the ground under
    /// its column it lies, a crystal in the air the ground smoothly under it, so it moves on
    /// without a jump. What lies `LOW` cells over the ground or higher, as the snow on the tree,
    /// stays.
    pub fn pose_snow(&self, snow: &Snowfall, between: f32, t: f32, posed: &mut Posed) {
        const LOW: f32 = 3.0;
        let edge = -self.rows / 2.0;
        let ground = self.ground.as_ref();
        let floor = ground.map_or(edge, Terrain::floor);
        let (up, reach) = (t * (edge - floor), edge - floor + LOW);
        let raised = move |y: f32, high: f32| {
            let over = y - floor - high;
            y + up * ((reach - over) / reach).clamp(0.0, 1.0)
        };
        let grains = snow
            .grains(between)
            .map(|p| (p, ground.map_or(0.0, |g| g.height(p.at[0], p.at[2]))));
        let falling = snow
            .falling(between)
            .map(|p| (p, ground.map_or(0.0, |g| g.smooth_height(p.at[0], p.at[2]))));
        posed
            .blocks
            .extend(grains.chain(falling).map(|(p, high)| Instance {
                at: [p.at[0], raised(p.at[1], high), p.at[2]],
                size: p.size,
                below: 0.0,
                spin: p.spin,
                boxed: 0.0,
                rgb: self.snow_rgb,
                tilt: p.tilt,
                thick: 1.0,
                snow: true,
            }));
    }

    pub fn camera(&self, t: f32) -> Camera {
        Camera::at(self.framing, self.columns, self.rows, t)
    }

    /// Whether anything of the intro still moves `s` seconds into it: the tree gathering, or its
    /// lights coming on once it stands.
    pub fn moving(&self, s: f32) -> bool {
        self.timeline.standing(s) < self.lights.lit()
    }

    /// A day's square `size` across in the calendar at `at`, `lifted` (0 to 1) of the way into the
    /// sky, which lies over the 3D view or, `view` 1, under the bar face on. The flat look insets a
    /// block by `INSET` of its side, so the block is drawn as much larger.
    fn tile(&self, at: Vec3, lifted: f32, size: f32, rgb: Rgb, t: f32, view: f32) -> Instance {
        let size = size / (1.0 - 2.0 * INSET * t);
        let (spin, tilt) = board_turn(lifted, view);
        let q = turning(spin, tilt, at);
        let sky: Vec3 =
            std::array::from_fn(|a| self.sky[a] + (self.flat_sky[a] - self.sky[a]) * view);
        Instance {
            at: [0, 1, 2].map(|a| sky[a] * lifted + q[a]),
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

    /// The year's `green`th green day's square, `wave` of the way along the year, `s` seconds into
    /// the intro, `size` at most: blank as it is laid down, then green as it pops.
    #[allow(clippy::too_many_arguments)]
    fn greening(
        &self,
        at: Vec3,
        wave: f32,
        green: usize,
        rgb: Rgb,
        size: f32,
        s: f32,
        lifted: f32,
        t: f32,
        view: f32,
    ) -> Instance {
        let laid = intro::soft(self.timeline.laying(wave, s));
        let since = self.timeline.greened(green, s);
        if since < 0.0 {
            return self.tile(at, lifted, size * laid, self.blank, t, view);
        }
        let kick = intro::kick(since, self.timeline.green_pop());
        let out = kick.max(0.0) * self.square;
        let jump = kick * JUMP * self.square * (1.0 - view);
        let swell = 1.0 + kick * SWELL;
        let mut tile = self.tile(
            [at[0], at[1] + jump, out],
            lifted,
            size * laid * swell,
            rgb,
            t,
            view,
        );
        tile.rgb = mix_rgb(rgb, [255; 3], BRIGHTEN * kick.max(0.0));
        tile.thick = TILE + (1.0 - TILE) * kick.max(0.0) * (1.0 - view);
        tile
    }

    /// Every piece with the camera at `t`, 0 the 3D view and 1 flat, `s` seconds into the intro, as
    /// the app asks for the 3D view or (`view` 1) the flat one.
    pub fn pose(&self, t: f32, s: f32, view: f32) -> Posed {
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
                Enter::Fall {
                    from,
                    rgb,
                    wave,
                    green,
                    leave,
                } => {
                    let f = ((g - leave) / FALL).clamp(0.0, 1.0);
                    if f < 1.0 {
                        let tile =
                            self.greening(from, wave, green, rgb, self.square, s, lifted, t, view);
                        instance = dropping(tile, instance, f);
                        instance.rgb = mix_rgb(tile.rgb, p.rgb, f);
                    }
                }
                Enter::Pop {
                    from,
                    rgb,
                    wave,
                    green,
                    order,
                    leave,
                } => {
                    let since = self.timeline.popping(order, s);
                    let left = 1.0 - smoothstep(0.0, SHRINK, since);
                    if left > 0.0 {
                        let square = self.greening(
                            from,
                            wave,
                            green,
                            rgb,
                            self.square * left,
                            s,
                            lifted,
                            t,
                            view,
                        );
                        if square.size > 0.0 {
                            posed.blocks.push(square);
                        }
                    }
                    let f = ((g - leave) / FALL).clamp(0.0, 1.0);
                    if f < 1.0 {
                        let popped = POP
                            * self.square
                            * (smoothstep(0.0, BURST, since)
                                + BALL_KICK * intro::kick(since, intro::BALL_POP));
                        let mut ball =
                            self.tile([from[0], from[1], POP_OUT], lifted, popped, rgb, 1.0, view);
                        ball.size = popped;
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
        self.lights
            .pose(self.timeline.standing(s), flat, &mut posed.lights);
        // The ground is depth. Face on in the intro it is folded away into the trunk's foot, and
        // unfolds as the camera turns; once a finger lays the view flat it turns into its own cut
        // instead (`Terrain::pose`), `t` being the finger's `view` then.
        if let Some(ground) = &self.ground {
            let (lo, hi) = ground.bounds();
            let far = lo[0].abs().max(hi[0]).hypot(lo[1].abs().max(hi[1]));
            let (whole, lay) = if view > 0.0 {
                (1.0, view)
            } else {
                (1.0 - flat, 0.0)
            };
            ground.pose(
                |r| intro::grown(g, GROUND_FROM + RIPPLE * (r / far).min(1.0), GROW),
                whole,
                [lay, -self.rows / 2.0],
                &mut posed.blocks,
            );
        }
        for l in &self.leftovers {
            let laid = intro::soft(self.timeline.laying(l.wave, s));
            let left = 1.0 - smoothstep(0.0, GROW, snowing - l.fade);
            if left * laid > 0.0 {
                posed.blocks.push(self.tile(
                    l.at,
                    lifted,
                    self.square * left * laid,
                    l.rgb,
                    t,
                    view,
                ));
            }
        }
        // An empty day's square rises into the sky with the rest, whitens there just before it
        // lets go, and shrinks away as its crystal grows out of it. Face on, the crystal grows where
        // the sky lying level would have let it go, so the square goes there as it whitens.
        for f in &self.snow {
            let Some((at, rgb, wave)) = f.from else {
                continue;
            };
            let laid = intro::soft(self.timeline.laying(wave, s));
            let since = snowing - f.lets_go;
            let left = 1.0 - smoothstep(0.0, CRACK, since);
            if left * laid > 0.0 {
                let white = smoothstep(-WHITEN, 0.0, since);
                let mut tile = self.tile(
                    at,
                    lifted,
                    self.square * left * laid,
                    mix_rgb(rgb, self.snow_rgb, white),
                    t,
                    view,
                );
                let k = white * view;
                for a in 0..2 {
                    tile.at[a] += (f.start[a] - tile.at[a]) * k;
                }
                posed.blocks.push(tile);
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

/// A level square slab `side` across and `thick` deep, its top's middle at `top`: a block tipped back
/// a quarter turn about the across axis, so its depth stands up.
pub(crate) fn slab(top: Vec3, side: f32, thick: f32, rgb: Rgb) -> Instance {
    Instance {
        at: [top[0], top[1] - thick / 2.0, top[2]],
        size: side,
        below: 0.0,
        spin: 0.0,
        boxed: 0.0,
        rgb,
        tilt: [0.0, -FRAC_PI_2],
        thick: thick / side,
        snow: false,
    }
}

/// How many of the snow's steps a scene lays to a cell. A crystal is about 1.3 of the snow's units
/// across, which on the home is about 15 pt on a 390 pt phone; a tree's cell there is 390 /
/// `columns` pt, a tenth larger in 3D. So the snow takes `SPLIT` steps to about as many pt as on
/// the home, at least the home's own, and no more than keeps its box within what a full year's box
/// holds at the home's (`MOST_STEPS`), as each step costs memory.
fn split(columns: usize, cells: [usize; 3]) -> usize {
    let wanted = (snow::SPLIT as f32 * 1.3 * 1.1 * 390.0 / 15.0 / columns.max(1) as f32).round();
    let volume = cells.iter().map(|&c| c as f32).product::<f32>();
    let room = (MOST_STEPS / volume.max(1.0)).cbrt().floor();
    (wanted.min(room) as usize).clamp(snow::SPLIT, MOST_SPLIT)
}

/// When, on the snow's clock, a flake at `start` that falls at most `terminal` of the snow's units
/// (`unit` cells) a second, and drifts `drift` of them, may let go without meeting any part of the
/// tree before that part is whole: by the soonest it could fall to a piece's top and drift with the
/// strongest wind to beside it, the piece is there.
fn ready(pieces: &[Piece], start: Vec3, terminal: f32, drift: f32, unit: f32) -> f32 {
    let wind = (snow::AIR.gust + snow::AIR.sway + drift) * unit;
    let (terminal, reach) = (terminal * unit, snow::REACH * unit);
    pieces
        .iter()
        .filter(|p| p.solid())
        .map(|p| {
            let (c, h) = p.bounds();
            let fall = ((start[1] - reach - c[1] - h[1]) / terminal).max(0.0);
            let apart = ((start[0] - c[0]).powi(2) + (start[2] - c[2]).powi(2)).sqrt();
            let drift = ((apart - h[0].max(h[2]) - reach - 0.2 * unit) / wind).max(0.0);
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

    /// The side of a block's face as the flat look draws it, inset by `INSET` of its side.
    fn face(b: &Instance) -> f32 {
        b.size * (1.0 - 2.0 * INSET * b.boxed)
    }
    use crate::view::{turn, PITCH, YAW};

    const DONE: f32 = f32::INFINITY;
    const GROUND: Rgb = [0x44, 0x55, 0x66];
    const EARTH: Rgb = [0x33, 0x22, 0x11];
    const HEAD: &str = "sky 000000 000000\nground 445566\nearth 332211\nsnow ffffff\nblank 333333\naxis 2\npaint l leaf 00ff00\npaint m leaf 00aa00\npaint o ornament ff0000\npaint s star ffff00\npaint t trunk 884400\npaint e empty 333333\n";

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
        let deep = world.pose(0.0, DONE, 0.0);
        assert_eq!(deep.stars.len(), 1);
        assert!(deep.blocks.iter().all(|b| b.rgb != [0xff, 0xff, 0]));
        let flat = world.pose(1.0, DONE, 0.0);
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
        // A grain is a step of the snow's grid, which this small tree lays finer than a cell.
        assert!(snow.unit() < 1.0);
        assert!(
            (lowest - (floor + snow::GRAIN * snow.unit() / 2.0)).abs() < 1e-5,
            "the rest lie on the ground: {lowest}"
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
    fn a_flake_is_a_crystal_a_little_over_a_unit_of_the_snow_across_and_its_grains_smaller() {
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
            assert!(falling
                .iter()
                .all(|p| (p.size - snow::FLYING * snow.unit()).abs() < 1e-6));
            seen.push(looks_across(&falling) / snow.unit());
        }
        assert!(seen.len() > 5, "it fell a while, grown");
        seen.sort_by(f32::total_cmp);
        let median = seen[seen.len() / 2];
        assert!(
            (1.1..=1.45).contains(&median) && FLAKE == 1.0,
            "about 1.3 of the snow's units across on the canvas: {median}"
        );
        let mut posed = Posed::default();
        world.pose_snow(&snow, 0.0, 0.0, &mut posed);
        assert_eq!(snow.in_air().count(), 1, "the second still waits");
        assert!(
            posed
                .blocks
                .iter()
                .all(|b| b.size <= snow::GRAIN * snow.unit() + 1e-6)
                && snow::GRAIN < FLAKE
        );
    }

    #[test]
    fn a_smaller_tree_lays_its_snow_finer_so_a_crystal_looks_about_as_large_as_on_the_home() {
        for (name, text, steps) in [
            ("full", include_str!("../fixtures/full.scene"), 5),
            ("half", include_str!("../fixtures/half.scene"), 6),
            ("sparse", include_str!("../fixtures/sparse.scene"), 9),
        ] {
            let world = World::new(&Scene::parse(text).unwrap(), 1);
            let snow = world.snowfall();
            let split = snow::SPLIT as f32 / snow.unit();
            assert!(
                (split - steps as f32).abs() < 1e-4,
                "{name}: {split} steps to a cell"
            );
            let [a, b, c] = snow.steps_in_box();
            assert!(
                (a * b * c) as f32 <= MOST_STEPS,
                "{name}: a box of {a}x{b}x{c} steps"
            );
            // About 1.3 units across, on a 390 pt phone whose grid is 390 pt wide, a tenth larger in 3D.
            let pt = 1.3 * snow.unit() * 390.0 / world.columns * 1.1;
            assert!(
                (14.0..21.0).contains(&pt),
                "{name}: a crystal about {pt} pt across"
            );
        }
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
        // A sky low enough over this small tree that some flakes would reach it before it is whole.
        let world = World::under(&Scene::parse(&text).unwrap(), 3, 0.8);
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

    /// The ground's blocks in a frame: those in its grass or its earth.
    fn ground_in(posed: &Posed, scene: &Scene) -> Vec<Instance> {
        posed
            .blocks
            .iter()
            .filter(|b| scene.ground.contains(&b.rgb) || b.rgb == scene.earth)
            .copied()
            .collect()
    }

    /// The box a block fills as the shader draws it in the 3D view (its cube, `thick` deep and
    /// reaching `below` down before it turns, turned by its spin and tilt): its low and high
    /// corners.
    fn extent(b: &Instance) -> (Vec3, Vec3) {
        let half = b.size / 2.0;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for x in [-half, half] {
            for y in [-half - b.below, half] {
                for z in [-half * b.thick, half * b.thick] {
                    let v = turning(b.spin, b.tilt, [x, y, z]);
                    for a in 0..3 {
                        lo[a] = lo[a].min(b.at[a] + v[a]);
                        hi[a] = hi[a].max(b.at[a] + v[a]);
                    }
                }
            }
        }
        (lo, hi)
    }

    /// The top of the ground as a frame draws it over a point across and in depth, if any of it
    /// lies there.
    fn ground_top(ground: &[Instance], x: f32, z: f32) -> Option<f32> {
        ground
            .iter()
            .map(extent)
            .filter(|(lo, hi)| lo[0] < x && x < hi[0] && lo[2] < z && z < hi[2])
            .map(|(_, hi)| hi[1])
            .reduce(f32::max)
    }

    /// Where snow can come to rest across and in depth: from its box's low corner to its high one.
    fn footprint(snow: &Snowfall) -> ([f32; 2], [f32; 2]) {
        let reach = snow::REACH * snow.unit();
        let (lo, hi) = (snow.inside([-1e4; 3]), snow.inside([1e4; 3]));
        (
            [lo[0] - reach, lo[2] - reach],
            [hi[0] + reach, hi[2] + reach],
        )
    }

    /// The middles of the cells across and in depth of a footprint.
    fn cells_of((lo, hi): ([f32; 2], [f32; 2])) -> Vec<[f32; 2]> {
        let across = (hi[0] - lo[0]).round() as usize;
        let deep = (hi[1] - lo[1]).round() as usize;
        (0..deep)
            .flat_map(|k| {
                (0..across).map(move |i| [lo[0] + i as f32 + 0.5, lo[1] + k as f32 + 0.5])
            })
            .collect()
    }

    /// The height of the snow's floor, which the trunk and the ground's lowest tops stand on.
    fn floor_of(scene: &Scene) -> f32 {
        -(scene.rows as f32) / 2.0 - ground(scene)
    }

    #[test]
    fn the_ground_is_blocks_over_just_where_snow_can_lie_level_under_the_tree_and_hilly_beyond() {
        // Debug builds, as `verify` runs the tests, look at the middling year alone.
        let years = if cfg!(debug_assertions) {
            &YEARS[1..2]
        } else {
            &YEARS[..]
        };
        for (n, (name, text)) in years.iter().enumerate() {
            let scene = Scene::parse(text).unwrap();
            let floor = floor_of(&scene);
            let trunk_rgb = scene
                .cell(Spot {
                    column: scene.axis,
                    row: scene.rows - 1,
                })
                .unwrap()
                .rgb;
            let mut maps = Vec::new();
            for seed in [1, 2] {
                let world = World::new(&scene, seed);
                if n == 0 && seed == 1 {
                    assert_eq!(
                        World::new(&scene, seed).ground,
                        world.ground,
                        "{name}: the same seed, the same ground"
                    );
                }
                let posed = world.pose(0.0, DONE, 0.0);
                let blocks = ground_in(&posed, &scene);
                let print = footprint(&world.snowfall());
                let (lo, hi) = print;
                for [x, z] in [
                    [lo[0] - 0.25, 0.0],
                    [hi[0] + 0.25, 0.0],
                    [0.0, lo[1] - 0.25],
                    [0.0, hi[1] + 0.25],
                ] {
                    assert_eq!(
                        ground_top(&blocks, x, z),
                        None,
                        "{name}: ground beyond where snow can lie, at {x},{z}"
                    );
                }
                let mut heights = std::collections::HashMap::new();
                for [x, z] in cells_of(print) {
                    let top = ground_top(&blocks, x, z).unwrap_or_else(|| {
                        panic!("{name}: no ground where snow can lie, at {x},{z}")
                    });
                    let high = top - floor;
                    assert!(
                        (high - high.round()).abs() < 1e-4 && (0.0..=3.0).contains(&high.round()),
                        "{name}: a column {high} cells high at {x},{z}"
                    );
                    heights.insert([x.floor() as i32, z.floor() as i32], high.round() as i32);
                }
                for (&[x, z], &h) in &heights {
                    for next in [[x + 1, z], [x, z + 1]] {
                        if let Some(&n) = heights.get(&next) {
                            assert!((n - h).abs() <= 1, "{name}: {h} beside {n} at {x},{z}");
                        }
                    }
                }
                assert!(
                    heights.values().any(|&h| h > 1),
                    "{name}, seed {seed}: no hills"
                );
                for p in world.pieces.iter().filter(|p| p.solid()) {
                    let (c, h) = p.bounds();
                    for (&[x, z], &high) in &heights {
                        let middle = [x as f32 + 0.5, z as f32 + 0.5];
                        if (middle[0] - c[0]).abs() < h[0] + 0.5
                            && (middle[1] - c[2]).abs() < h[2] + 0.5
                        {
                            assert_eq!(high, 0, "{name}: a hill under the tree at {middle:?}");
                        }
                    }
                }
                let foot = posed
                    .blocks
                    .iter()
                    .filter(|b| b.rgb == trunk_rgb)
                    .map(|b| extent(b).0[1])
                    .fold(f32::MAX, f32::min);
                assert!(
                    (foot - floor).abs() < 1e-4,
                    "{name}: the trunk stands on the ground"
                );
                maps.push(heights);
            }
            assert_ne!(maps[0], maps[1], "{name}: another seed, other hills");
        }
    }

    /// Trees whose foot the ground must not hide: the app's years, a small one, and a year without
    /// a green day, its trunk and star alone.
    fn feet() -> Vec<(String, Scene)> {
        let mut trees: Vec<(String, Scene)> = YEARS
            .iter()
            .map(|(name, text)| (name.to_string(), Scene::parse(text).unwrap()))
            .collect();
        trees.push((
            "small".into(),
            scene(&[
                ".....", ".....", "..s..", "..l..", ".lll.", "lllll", "..t..",
            ]),
        ));
        trees.push(("bare".into(), scene(&["..s..", "..t..", "..t..", "..t.."])));
        trees
    }

    #[test]
    fn no_hill_hides_the_trunk_or_the_lowest_leaves_from_the_3d_view() {
        let [_, _, eye] = turn(YAW, PITCH);
        for (name, scene) in feet() {
            let floor = floor_of(&scene);
            for seed in 1..=4 {
                let world = World::new(&scene, seed);
                let ground = world.ground.as_ref().unwrap();
                let tallest = world
                    .ground
                    .as_ref()
                    .map(|g| g.columns().map(|(_, h, _)| h).max().unwrap_or(0))
                    .unwrap();
                let mut looked = 0;
                for p in world.pieces.iter().filter(|p| p.solid()) {
                    let (c, h) = p.bounds();
                    let bottom = c[1] - h[1];
                    if bottom >= floor + f32::from(terrain::HIGHEST) {
                        continue;
                    }
                    // Along the edges of its bottom that face the 3D view, the right and the front.
                    for k in 0..=8 {
                        let s = k as f32 / 4.0 - 1.0;
                        for from in [
                            [c[0] + h[0] + 1e-3, bottom + 1e-3, c[2] + s * h[2]],
                            [c[0] + s * h[0], bottom + 1e-3, c[2] + h[2] + 1e-3],
                        ] {
                            looked += 1;
                            let mut t = 0.0;
                            while from[1] + t * eye[1] < floor + f32::from(terrain::HIGHEST) {
                                let at: Vec3 = std::array::from_fn(|a| from[a] + t * eye[a]);
                                assert!(
                                    at[1] >= floor + ground.height(at[0], at[2]) - 1e-3,
                                    "{name}, seed {seed}: the ground hides {from:?} at {at:?}"
                                );
                                t += 0.05;
                            }
                        }
                    }
                }
                assert!(looked > 0 && tallest > 0, "{name}, seed {seed}");
            }
        }
    }

    #[test]
    fn a_tap_on_the_ground_s_hills_or_its_cut_edge_snows_there_and_never_into_the_ground() {
        let scene = scene(&[
            ".....", ".....", ".....", "..l..", ".lll.", "lllll", "..t..",
        ]);
        let floor = floor_of(&scene);
        // The edges toward the view, across and in depth, where the 3D view shows the cut edge.
        let front = |g: &Terrain, [x, z]: [f32; 2]| {
            let (_, hi) = g.bounds();
            x > hi[0] - 1.0 || z > hi[1] - 1.0
        };
        // The first seed whose ground rises along them.
        let world = (1..)
            .map(|seed| World::new(&scene, seed))
            .find(|w| {
                let g = w.ground.as_ref().unwrap();
                g.columns()
                    .filter(|&(c, h, _)| h > 0 && front(g, c))
                    .count()
                    > 6
            })
            .unwrap();
        let ground = world.ground.as_ref().unwrap();
        let mut snow = world.snowfall();
        let print = footprint(&snow);
        let bounds = ground.bounds();
        assert!(
            (0..2).all(|a| (print.0[a] - bounds.0[a]).abs() < 1e-4
                && (print.1[a] - bounds.1[a]).abs() < 1e-4),
            "the ground is where snow can lie: {print:?}, {bounds:?}"
        );
        let (lo, hi) = print;
        let view = world.camera(0.0);
        // Each such column's top, and the middle of its cut side, wherever the view shows it.
        // Debug builds, as `verify` runs the tests, tap every sixth column.
        let every = if cfg!(debug_assertions) { 6 } else { 1 };
        let tapped: Vec<([f32; 2], Vec3)> = cells_of(print)
            .into_iter()
            .filter(|&c| front(ground, c))
            .step_by(every)
            .flat_map(|[x, z]| {
                let side = if x > hi[0] - 1.0 {
                    [hi[0], floor - 0.5, z]
                } else {
                    [x, floor - 0.5, hi[1]]
                };
                [
                    ([x, z], [x, floor + ground.height(x, z), z]),
                    ([x, z], side),
                ]
            })
            .filter(|(_, at)| view.project(*at).iter().all(|v| v.abs() < 1.0))
            .collect();
        assert!(tapped.len() * every > 20, "{} in view", tapped.len());
        // A flake lets go where the press was, just clear of what it touched toward the eye, so it
        // lands on that column or the next.
        let near = |at: Vec3, x: f32, z: f32| (at[0] - x).abs() < 1.5 && (at[2] - z).abs() < 1.5;
        for (n, &([x, z], at)) in tapped.iter().enumerate() {
            let before = snow.grains(1.0).filter(|g| near(g.at, x, z)).count();
            let clip = view.project(at);
            for f in world.dropped(&snow, Some(clip), 0.0, n as u64, snow.seconds()) {
                assert!(snow.clear(f.at), "a tap at {at:?} buried at {:?}", f.at);
                assert!(snow.add(f));
            }
            snow.settle();
            let after = snow.grains(1.0).filter(|g| near(g.at, x, z)).count();
            assert!(
                after > before,
                "no snow by the column at {x},{z} that a tap at {at:?} touched"
            );
        }
        let grains: Vec<snow::Piece> = snow.grains(1.0).collect();
        let half = snow::GRAIN * snow.unit() / 2.0;
        for g in &grains {
            let [x, y, z] = g.at;
            assert!(
                lo[0] < x && x < hi[0] && lo[1] < z && z < hi[1],
                "a grain beyond the ground at {:?}",
                g.at
            );
            let top = floor + ground.height(x, z);
            assert!(
                y - half >= top - 1e-4,
                "a grain in the ground at {:?}, under {top}",
                g.at
            );
        }
    }

    #[test]
    fn the_ground_rises_from_the_trunk_s_foot_as_the_tree_gathers_and_flat_shows_its_cut() {
        let world = year();
        let scene = {
            let mut text = String::from(HEAD);
            text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lml.\nrow ..t..\n";
            Scene::parse(&text).unwrap()
        };
        let tl = world.timeline;
        // The frame `s` seconds into the intro as the app shows it, in 3D or (`view` 1) flat.
        let frame = |s: f32, view: f32| {
            let t = tl.camera(s).unwrap_or(0.0);
            world.pose(t + (1.0 - t) * view, s, view)
        };
        let whole = ground_in(&frame(DONE, 0.0), &scene);
        assert!(!whole.is_empty(), "the ground shows once the tree stands");
        let (lo, hi) = world.ground.as_ref().unwrap().bounds();
        let (foot, corner) = ([0.0, 0.0], [hi[0] - 0.5, hi[1] - 0.5]);
        let top = |blocks: &[Instance], [x, z]: [f32; 2]| ground_top(blocks, x, z);
        let gathers = -tl.gathering(0.0);
        let mut s = 0.0;
        while s < gathers {
            assert!(
                ground_in(&frame(s, 0.0), &scene).is_empty(),
                "none while the calendar lies face on, {s} s in"
            );
            s += 1.0 / 60.0;
        }
        let (mut rising, mut foot_first) = (0, 0);
        loop {
            let posed = frame(s, 0.0);
            let ground = ground_in(&posed, &scene);
            if posed.blocks.iter().any(|b| b.rgb == [0x88, 0x44, 0]) {
                for c in [foot, corner, lo.map(|v| v + 0.5)] {
                    assert_eq!(
                        top(&ground, c),
                        top(&whole, c),
                        "whole by the time the trunk stands up on it, {s} s in"
                    );
                }
                break;
            }
            if !ground.is_empty() && ground != whole {
                rising += 1;
                if top(&ground, foot).is_some() && top(&ground, corner).is_none() {
                    foot_first += 1;
                }
            }
            s += 1.0 / 60.0;
        }
        assert!(rising > 5, "it comes in over several frames");
        assert!(foot_first > 0, "from the trunk's foot outward");

        let extent_of = |g: &[Instance]| {
            g.iter()
                .map(extent)
                .map(|(lo, hi)| hi[0] - lo[0])
                .fold(0.0, f32::max)
        };
        // A finger laying the view flat never takes the ground away: its columns stay whole past
        // half way, as its front face takes on the cells of its cut.
        let turning = ground_in(&world.pose(0.5, DONE, 0.5), &scene);
        assert_eq!(extent_of(&turning), extent_of(&whole), "whole half way");
        assert!(turning.iter().any(|b| b.boxed == 0.5), "cells on its face");
        // Flat, the tree still stands on ground, its hills as they stood: whole cells on the
        // faces it shows the front, the floor at the grid's bottom edge, where the flat trunk
        // ends. Each column across shows grass on top of what stands highest there, and the front
        // one earth below, past the canvas's bottom edge.
        let cut = ground_in(&frame(DONE, 1.0), &scene);
        let edge = -world.rows / 2.0;
        assert!(!cut.is_empty(), "the flat view has its ground");
        let ground = world.ground.as_ref().unwrap();
        let mut x = lo[0] + 0.5;
        while x < hi[0] {
            let here: Vec<&Instance> = cut.iter().filter(|b| b.at[0] == x).collect();
            let highest = (0..(hi[1] - lo[1]) as usize)
                .map(|k| ground.height(x, lo[1] + k as f32 + 0.5))
                .fold(0.0, f32::max);
            let top = here.iter().map(|b| b.at[1]).fold(f32::MIN, f32::max);
            assert!((top - (edge + highest - 0.5)).abs() < 1e-4, "{x}: {top}");
            let lowest = here.iter().map(|b| b.at[1]).fold(f32::MAX, f32::min);
            assert!(lowest < edge - 28.0, "{x}: earth down to {lowest}");
            assert!(here.iter().all(|b| b.size == 1.0 && b.boxed == 1.0));
            assert!(here
                .iter()
                .any(|b| b.at[1] == top && scene.ground.contains(&b.rgb)));
            x += 1.0;
        }

        // The calendar alone, while GitHub answers, has none.
        let mut text = HEAD.replace("axis 2\n", "");
        text += "day 0 6 e\nday 1 0 e\n";
        let waiting = World::new(&Scene::parse(&text).unwrap(), 1);
        assert!(waiting.waiting);
        for s in [0.0, 5.0, DONE] {
            assert!(ground_in(&waiting.pose(1.0, s, 0.0), &scene).is_empty());
            assert!(ground_in(&waiting.pose(0.0, s, 0.0), &scene).is_empty());
        }
    }

    /// Two weeks of three: a green day that becomes the top leaf, one that becomes a leaf below, an
    /// empty day that becomes a flake and one that does not.
    fn year() -> World {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lml.\nrow ..t..\n";
        text += "day 1 5 l leaf 2 3\nday 1 6 e\nday 2 0 m leaf 2 4\nday 2 1 e\n";
        text += "flake 1 0.5 0 3000 3\n";
        World::new(&Scene::parse(&text).unwrap(), 1)
    }

    /// The squares of a world's calendar `s` seconds into the intro, seen flat: where each lies
    /// across and up, and its size and colour.
    fn squares(world: &World, s: f32) -> Vec<([f32; 2], f32, Rgb)> {
        let posed = world.pose(1.0, s, 0.0);
        assert!(posed.balls.is_empty() && posed.stars.is_empty());
        posed
            .blocks
            .iter()
            .map(|b| ([b.at[0], b.at[1]], face(b), b.rgb))
            .collect()
    }

    #[test]
    fn the_calendar_lays_itself_down_in_a_wave_then_its_green_days_pop_one_at_a_time() {
        let world = year();
        assert!(squares(&world, 0.0).is_empty(), "nothing yet");
        // When each square first shows, and each green one; the days in the order of the year.
        let mut laid: Vec<([f32; 2], f32)> = Vec::new();
        let mut greened: Vec<([f32; 2], f32)> = Vec::new();
        let mut peak = 0.0f32;
        let end = -world.timeline.gathering(0.0);
        for k in 1..(end * 100.0) as usize {
            let s = k as f32 * 0.01;
            for (at, size, rgb) in squares(&world, s) {
                // A green day jumps as it pops, up and back, 1.2 squares at most, and flashes.
                let (seen, reach) = if rgb == world.blank {
                    (&mut laid, 0.0)
                } else {
                    (&mut greened, 1.3 * world.square)
                };
                if !seen
                    .iter()
                    .any(|(a, _)| a[0] == at[0] && (a[1] - at[1]).abs() <= reach)
                {
                    seen.push((at, s));
                }
                if rgb == world.blank {
                    peak = peak.max(size / world.square);
                }
            }
        }
        assert_eq!(laid.len(), 4, "every day lays down blank: {laid:?}");
        assert_eq!(greened.len(), 2, "and each green day pops on it");
        // Weeks run across and weekdays down; the wave runs along the weeks, slanting down.
        let order = |seen: &[([f32; 2], f32)]| {
            let mut by_time = seen.to_vec();
            by_time.sort_by(|a, b| a.1.total_cmp(&b.1));
            by_time.iter().map(|(at, _)| *at).collect::<Vec<_>>()
        };
        let laid_order = order(&laid);
        let wave_of = |at: &[f32; 2]| at[0] - 1.5 * at[1];
        assert!(
            laid_order
                .windows(2)
                .all(|w| wave_of(&w[0]) <= wave_of(&w[1]) + 1e-4),
            "first week first, each weekday a little behind: {laid_order:?}"
        );
        // Weeks run across and weekdays down: the green days pop in the year's order.
        let year_of = |at: &[f32; 2]| (at[0] * 1000.0).round() * 1000.0 - at[1];
        assert!(
            order(&greened)
                .windows(2)
                .all(|w| year_of(&w[0]) < year_of(&w[1])),
            "the green days pop one at a time in the year's order"
        );
        for (at, s) in &greened {
            let (_, under) = laid
                .iter()
                .find(|(a, _)| a[0] == at[0] && (a[1] - at[1]).abs() < world.square)
                .unwrap();
            assert!(
                s - under >= 0.3,
                "a square has settled before its day pops green"
            );
        }
        assert!(
            (1.03..1.15).contains(&peak),
            "a soft spring, a little over: {peak}"
        );
        // Settled, the blank squares under the green ones are gone and every square is whole.
        let done = squares(&world, end - 0.01);
        assert_eq!(done.len(), 4);
        assert!(done
            .iter()
            .all(|(_, size, _)| (size / world.square - 1.0).abs() < 0.1));
        let colours: Vec<_> = done.iter().map(|d| d.2).collect();
        for rgb in [[0, 0xff, 0], [0, 0xaa, 0], [0x33; 3]] {
            assert!(colours.contains(&rgb), "{rgb:?} in {colours:?}");
        }
    }

    #[test]
    fn each_green_day_kicks_out_on_its_own_and_settles_back_before_the_calendar_lifts() {
        let world = year();
        let lifts = -world.timeline.gathering(0.0);
        // The green squares of the calendar `s` seconds in, seen in the 3D view or flat (`view` 1):
        // before the lift, nothing else is drawn.
        let greens = |s: f32, view: f32| -> Vec<Instance> {
            world
                .pose(1.0, s, view)
                .blocks
                .into_iter()
                .filter(|b| b.rgb != world.blank)
                .collect()
        };
        let from = (1..300)
            .map(|k| k as f32 * 0.01)
            .find(|&s| !greens(s, 0.0).is_empty())
            .unwrap();
        assert_eq!(greens(from, 0.0).len(), 1, "one at a time");
        let x = greens(from, 0.0)[0].at[0];
        let day = |s: f32, view: f32| *greens(s, view).iter().find(|b| b.at[0] == x).unwrap();
        let rest = day(lifts - 0.01, 0.0);
        for (view, swell, jump, thick) in [
            (0.0, 1.0 + SWELL, super::JUMP, 1.0),
            (1.0, 1.0 + SWELL, 0.0, TILE),
        ] {
            let (mut size, mut up, mut bright, mut deep) = (0.0f32, 0.0f32, 0u8, 0.0f32);
            for k in 0..60 {
                let b = day(from + k as f32 * 0.002, view);
                size = size.max(face(&b) / world.square);
                up = up.max((b.at[1] - rest.at[1]) / world.square);
                bright = bright.max(b.rgb[0]);
                deep = deep.max(b.thick);
            }
            assert!(
                (deep - thick).abs() < 0.03,
                "from a tile to {thick} deep, not {deep}"
            );
            assert!(
                (size - swell).abs() < 0.03,
                "it swells to {swell} times its square, not {size}"
            );
            assert!(
                (up - jump).abs() < 0.03,
                "and jumps {jump} squares, not {up}"
            );
            assert!(bright > 0x60, "and flashes toward white: {bright}");
        }
        let popped = from + world.timeline.green_pop();
        assert!(popped < lifts, "settled while the calendar lies still");
        let settled = day(popped, 0.0);
        assert_eq!((settled.at, settled.rgb), (rest.at, rest.rgb));
        assert!((settled.size - rest.size).abs() < 1e-3 * world.square);
    }

    #[test]
    fn without_the_tree_the_calendar_lays_down_blank_and_waits_where_the_tree_will_lay_it() {
        let mut text = String::from(
            "sky 000000 000000\nground 445566\nearth 332211\nsnow ffffff\nblank 333333\npaint e empty 333333\n",
        );
        text += "day 1 5 e\nday 1 6 e\nday 2 0 e\nday 2 1 e\n";
        let waiting = World::under(&Scene::parse(&text).unwrap(), 1, 0.97);
        assert!(waiting.waiting);
        assert_eq!(
            waiting.timeline.stage(f32::INFINITY),
            intro::Stage::Calendar
        );
        let all = squares(&waiting, f32::INFINITY);
        assert_eq!(all.len(), 4, "laid down whole, it waits");
        assert!(all
            .iter()
            .all(|d| d.1 == waiting.square && d.2 == waiting.blank));
        // A tree answered later lays the same days in the same places on the canvas, where a world's
        // cells are its columns across the grid.
        let mut tree = year();
        tree.timeline.answer(0.5);
        let on_canvas = |world: &World, (at, size, _): ([f32; 2], f32, Rgb)| {
            [at[0], at[1], size].map(|v| v / world.columns)
        };
        for s in [0.1, 0.25, 0.45] {
            let mut blank: Vec<_> = squares(&waiting, s)
                .into_iter()
                .map(|d| on_canvas(&waiting, d))
                .collect();
            let mut laid: Vec<_> = squares(&tree, s)
                .into_iter()
                .map(|d| on_canvas(&tree, d))
                .collect();
            for v in [&mut blank, &mut laid] {
                v.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            }
            assert_eq!(blank.len(), laid.len(), "at {s}");
            for (a, b) in blank.iter().zip(&laid) {
                assert!(
                    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4),
                    "at {s}: {a:?} against {b:?}"
                );
            }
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
        world.pose_snow(&snow, 0.5, 0.0, &mut posed);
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
                .pose(t, s, 0.0)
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
        let start = -world.timeline.gathering(0.0);
        let calendar = tiles(start);
        assert_eq!(calendar.len(), 4, "every day's square");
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
    fn in_the_flat_view_the_calendar_slides_up_face_on_to_lie_under_the_bar() {
        let world = year();
        let start = -world.timeline.gathering(0.0);
        let tiles = |s: f32| {
            world
                .pose(1.0, s, 1.0)
                .blocks
                .into_iter()
                .filter(|b| b.thick == TILE)
                .collect::<Vec<_>>()
        };
        let calendar = tiles(start);
        let sky = tiles(start + LIFT);
        assert_eq!(sky.len(), calendar.len());
        for (a, b) in calendar.iter().zip(&sky) {
            assert_eq!((b.spin, b.tilt), (0.0, [0.0; 2]), "face on");
            assert!((b.at[0] - a.at[0]).abs() < 1e-4, "straight up");
            assert!(
                (b.at[1] - a.at[1] - (sky[0].at[1] - calendar[0].at[1])).abs() < 1e-4,
                "as one board"
            );
        }
        // The flat view shows the grid's clip units; the bar ends at the default under-bar height.
        let bar = (1.0 - SKY_TOP) * world.rows / 2.0;
        let top = sky
            .iter()
            .map(|b| b.at[1] + face(b) / 2.0)
            .fold(f32::MIN, f32::max);
        let pitch = world.square / intro::SQUARE;
        assert!(
            top <= bar + 1e-4 && top > bar - pitch,
            "its top square just under the bar: {top} against {bar}"
        );
    }

    #[test]
    fn green_days_fall_from_the_sky_lowest_first_and_empty_ones_let_go_there() {
        let world = year();
        // A day on its way down is a block between a tile and a cube; one falls at a time here.
        let falling = |s: f32| {
            let t = world.timeline.camera(s).unwrap_or(0.0);
            world
                .pose(t, s, 0.0)
                .blocks
                .into_iter()
                .find(|b| b.thick > TILE && b.thick < 1.0 && b.rgb != GROUND && b.rgb != EARTH)
        };
        let start = -world.timeline.gathering(0.0);
        let mut paths: Vec<Vec<Instance>> = Vec::new();
        let mut was = false;
        for k in 0..400 {
            let now = falling(start + k as f32 * 0.01);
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
        let done = world.pose(0.0, DONE, 0.0);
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
            done.blocks
                .iter()
                .all(|b| b.thick == 1.0 || b.rgb == GROUND || b.rgb == EARTH),
            "the sky is gone"
        );

        // The empty day with a flake keeps its colour in the sky until just before it lets go, then
        // whitens; its square shrinks away as the snow takes it up, a crystal as wide, from there.
        let f = world.snow[0];
        let (at, rgb, _) = f.from.unwrap();
        let square = |snowing: f32| {
            let s = start + LIFT + snowing;
            let t = world.timeline.camera(s).unwrap_or(0.0);
            let lifted = world.timeline.lifted(s);
            let at = world.tile(at, lifted, 1.0, rgb, t, 0.0).at;
            world
                .pose(t, s, 0.0)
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
                .pose(0.0, DONE, 0.0)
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
    fn an_ornament_day_pops_into_its_ball_in_place_once_the_green_days_have_while_the_rest_wait() {
        let world = decorated();
        let leaf = |s: f32| {
            let mut blocks: Vec<_> = world
                .pose(1.0, s, 0.0)
                .blocks
                .into_iter()
                .filter(|b| b.rgb == [0, 0xff, 0])
                .map(|b| (b.at, b.size))
                .collect();
            blocks.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
            blocks
        };
        let start = -world.timeline.popping(0, 0.0);
        let end = -world.timeline.gathering(0.0);
        let (before, after) = (leaf(start - 0.01), leaf(end - 0.01));
        assert_eq!(before.len(), 1, "the leaf's day has popped green");
        assert_eq!(before[0].0, after[0].0, "and holds still");
        assert!((before[0].1 - after[0].1).abs() < 0.05 * world.square);
        assert!(world.pose(1.0, start - 0.01, 0.0).balls.is_empty());

        let ball = |s: f32| world.pose(1.0, s, 0.0).balls[0];
        let square = world.square;
        let sizes: Vec<f32> = (1..60)
            .map(|i| ball(start + i as f32 * 0.01).size)
            .collect();
        let peak = sizes.iter().cloned().fold(0.0, f32::max);
        let settled = ball(end - 0.01);
        assert!(
            (settled.size - POP * square).abs() < 0.1 * square,
            "{settled:?}"
        );
        assert!(
            (1.5..1.7).contains(&(peak / (POP * square))),
            "it kicks out to about 1.6 times its size: {peak}"
        );
        assert_eq!(settled.boxed, 1.0, "a flat disc while the camera is flat");
        assert_eq!(settled.rgb, [0xff, 0, 0]);
        assert_eq!(
            [settled.at[0], settled.at[1]],
            [ball(start + 0.01).at[0], ball(start + 0.01).at[1]],
            "it pops where its day lies"
        );

        let done = world.pose(0.0, f32::INFINITY, 0.0).balls[0];
        assert_eq!(
            (done.at[0], done.at[1], done.size),
            (0.0, -1.0, BALL),
            "it hangs on its cell"
        );
        assert_eq!(done.boxed, 0.0, "round once the camera has turned");
    }

    /// The trees the lights wind round: the app's three years, and a crown of four cells in a
    /// column under a star of one, as a year of four green days grows.
    fn lit() -> Vec<(&'static str, Scene)> {
        let tiny = format!(
            "{HEAD}lights ffe2a0\nrow ..s..\nrow ..l..\nrow ..o..\nrow ..l..\nrow ..l..\nrow ..t..\n"
        );
        YEARS
            .iter()
            .map(|(name, text)| (*name, Scene::parse(text).unwrap()))
            .chain([("tiny", Scene::parse(&tiny).unwrap())])
            .collect()
    }

    /// The bulbs as a frame draws them in the 3D view, `s` seconds into the intro.
    fn bulbs(world: &World, s: f32) -> Vec<Instance> {
        let t = world.timeline.camera(s).unwrap_or(0.0);
        world.pose(t, s, 0.0).lights
    }

    #[test]
    fn the_lights_wind_down_round_the_crown_just_outside_it_from_under_the_star() {
        for (name, scene) in lit() {
            let world = World::new(&scene, 1);
            let lit = bulbs(&world, DONE);
            assert!(lit.len() >= 4, "{name}: a string of {}", lit.len());
            let leafy = |r: usize| {
                scene
                    .row(r)
                    .iter()
                    .flatten()
                    .any(|c| matches!(c.kind, Kind::Leaf | Kind::Ornament))
            };
            let row_y = |r: usize| world.rows / 2.0 - r as f32;
            let top = row_y((0..scene.rows).find(|&r| leafy(r)).unwrap());
            let bottom = row_y((0..scene.rows).rev().find(|&r| leafy(r)).unwrap() + 1);
            let star = world.pieces.iter().find(|p| p.look == Look::Star).unwrap();
            let axis = scene.axis as f32 + 0.5 - world.columns / 2.0;
            let mut turned = 0.0;
            for (k, b) in lit.iter().enumerate() {
                let r = b.size / 2.0;
                // How near the closest block or ball comes; negative inside one.
                let near = world
                    .pieces
                    .iter()
                    .filter(|p| p.fold == Fold::Both)
                    .map(|p| {
                        let (c, h) = p.bounds();
                        match p.look {
                            Look::Ball => {
                                (0..3).map(|a| (b.at[a] - c[a]).powi(2)).sum::<f32>().sqrt() - h[0]
                            }
                            _ => {
                                let out: Vec<f32> =
                                    (0..3).map(|a| (b.at[a] - c[a]).abs() - h[a]).collect();
                                let past = out.iter().map(|d| d.max(0.0).powi(2)).sum::<f32>();
                                past.sqrt() + out.iter().cloned().fold(f32::MIN, f32::max).min(0.0)
                            }
                        }
                    })
                    .fold(f32::MAX, f32::min);
                assert!(
                    near >= r - 1e-3,
                    "{name}: bulb {k} at {:?} lies {near} from the tree, inside it",
                    b.at
                );
                assert!(
                    near <= r + 0.5,
                    "{name}: bulb {k} at {:?} hangs {near} off the tree",
                    b.at
                );
                assert!(
                    !star.touches(b.at, r),
                    "{name}: bulb {k} at {:?} is in the star",
                    b.at
                );
                assert!(
                    b.at[1] <= top && b.at[1] >= bottom,
                    "{name}: bulb {k} at {:?} is beyond the crown's rows, {top} to {bottom}",
                    b.at
                );
                if k > 0 {
                    let a = lit[k - 1].at;
                    assert!(b.at[1] <= a[1] + 1e-5, "{name}: bulb {k} climbs");
                    let step = (b.at[0] - axis).atan2(b.at[2]) - (a[0] - axis).atan2(a[2]);
                    // A turn back shows as nearly a whole turn on; past a ball the string may skip
                    // on by half a turn on a crown a cell wide.
                    let step = step.rem_euclid(std::f32::consts::TAU);
                    assert!(
                        step > 0.0 && step < 1.5 * std::f32::consts::PI,
                        "{name}: bulb {k} turns back by {}",
                        std::f32::consts::TAU - step
                    );
                    turned += step;
                    let apart = (0..3).map(|i| (b.at[i] - a[i]).powi(2)).sum::<f32>().sqrt();
                    assert!(apart > 2.0 * r, "{name}: bulbs {k} and {} touch", k - 1);
                }
            }
            let turns = turned / std::f32::consts::TAU;
            println!("{name}: {} bulbs over {turns:.2} turns", lit.len());
            // More than a turn to each tier of three or more, short of the string's ends.
            assert!(
                turns >= if name == "tiny" { 0.75 } else { 3.25 },
                "{name}: it winds round only {turns} times"
            );
        }
    }

    #[test]
    fn the_lights_come_on_one_by_one_from_the_top_once_the_star_has_spun_in_then_all_is_still() {
        for (name, scene) in lit() {
            let world = World::new(&scene, 1);
            let tl = world.timeline;
            let done = world.pose(0.0, DONE, 0.0);
            let string = &done.lights;
            let star = done.stars[0];
            let (mut first, mut last, mut still, mut rest) = (None, None, None, None);
            let mut s = 0.0;
            while rest.is_none() || s < rest.unwrap() + 2.0 {
                let posed = world.pose(tl.camera(s).unwrap_or(0.0), s, 0.0);
                let shown = posed.lights.len();
                if shown > 0 {
                    let spun = posed.stars[0];
                    assert!(
                        spun.size == star.size && spun.spin == star.spin,
                        "{name}: a bulb is on {s} s in, before the star has spun in"
                    );
                    first.get_or_insert(s);
                }
                assert!(
                    posed.lights.iter().zip(string).all(|(a, b)| a.at == b.at),
                    "{name}: {s} s in, the bulbs on are the string's first {shown}"
                );
                if shown == string.len() {
                    last.get_or_insert(s);
                }
                if posed.lights == *string && still.is_none() {
                    still = Some(s);
                }
                if let Some(at) = still {
                    assert_eq!(posed.lights, *string, "{name}: still from {at} s on");
                }
                if world.moving(s) {
                    assert!(rest.is_none(), "{name}: it moves again {s} s in");
                } else {
                    assert!(
                        still.is_some(),
                        "{name}: it rests {s} s in, its lights coming on"
                    );
                    rest.get_or_insert(s);
                }
                s += 1.0 / 120.0;
            }
            let star_in = -tl.gathering(0.0)
                + world
                    .pieces
                    .iter()
                    .find(|p| p.look == Look::Star)
                    .unwrap()
                    .enter
                    .whole();
            let [first, last, still, rest] = [first, last, still, rest].map(Option::unwrap);
            println!(
                "{name}: star in at {star_in:.2} s, tree stands at {:.2}, first bulb {first:.2}, last {last:.2}, still {still:.2}, rests {rest:.2}",
                -tl.standing(0.0)
            );
            assert!(first >= star_in, "{name}");
            assert!(
                rest - still < 0.1,
                "{name}: it rests soon after its lights are still"
            );
            assert!(
                (1.0..=2.0).contains(&(still - first)) || string.len() < 20,
                "{name}: the lights take {} s",
                still - first
            );
        }
    }

    #[test]
    fn seen_flat_the_bulbs_facing_the_viewer_stay_as_dots_on_the_tree_and_the_rest_fold_away() {
        for (name, scene) in lit() {
            let world = World::new(&scene, 1);
            let deep = world.pose(0.0, DONE, 0.0).lights;
            let half = world.pose(0.5, DONE, 0.5).lights;
            let flat = world.pose(1.0, DONE, 1.0).lights;
            // A crown a cell wide has no face for them to lie on.
            assert!(
                (!flat.is_empty() || name == "tiny") && flat.len() < deep.len(),
                "{name}: {} of {} stay flat",
                flat.len(),
                deep.len()
            );
            for b in &flat {
                let same = deep
                    .iter()
                    .find(|d| d.at == b.at)
                    .expect("a bulb of the string");
                assert_eq!(b.size, same.size, "{name}: as large as in 3D");
                // Face on, its middle lies on a leaf's or an ornament's cell.
                let on = (0..scene.rows).any(|row| {
                    (0..scene.columns).any(|column| {
                        let cell = scene.cell(Spot { column, row });
                        let x = column as f32 + 0.5 - world.columns / 2.0;
                        let y = world.rows / 2.0 - row as f32 - 0.5;
                        cell.is_some_and(|c| matches!(c.kind, Kind::Leaf | Kind::Ornament))
                            && (b.at[0] - x).abs() <= 0.5
                            && (b.at[1] - y).abs() <= 0.5
                    })
                });
                assert!(on, "{name}: a flat bulb at {:?} lies off the tree", b.at);
            }
            let folding = half
                .iter()
                .filter(|h| flat.iter().all(|f| f.at != h.at))
                .collect::<Vec<_>>();
            assert!(
                !folding.is_empty() && folding.iter().all(|h| h.size < deep[0].size),
                "{name}: the rest shrink away as the view turns"
            );
        }
    }

    /// The bulbs the finished tree shows in the 3D view, each side of its trunk: how many and how far
    /// from the trunk they lie on the screen on average, in cells. A bulb shows if nothing of the
    /// tree stands between it and the eye.
    fn shown_each_side(world: &World) -> [(usize, f32); 2] {
        let camera = world.camera(0.0);
        let eye = turn(YAW, PITCH)[2];
        let posed = world.pose(0.0, DONE, 0.0);
        let solid: Vec<&Piece> = world
            .pieces
            .iter()
            .filter(|p| p.fold == Fold::Both || p.look == Look::Star)
            .collect();
        let blocks: std::collections::HashSet<[i32; 3]> = solid
            .iter()
            .filter(|p| p.look == Look::Block)
            .map(|p| p.at.map(|v| (v * 2.0).round() as i32))
            .collect();
        let shift = |v: f32| (v - 0.5).rem_euclid(1.0) + 0.5 - 1.0;
        let (fx, fy) = (
            shift(world.columns / 2.0 + 0.5),
            shift(world.rows / 2.0 + 0.5),
        );
        let hidden = |b: &Instance| {
            (1..400).any(|k| {
                let p: Vec3 =
                    std::array::from_fn(|a| b.at[a] + eye[a] * (b.size / 2.0 + 0.05 * k as f32));
                let cell = [
                    ((p[0] - fx).round() + fx) * 2.0,
                    ((p[1] - fy).round() + fy) * 2.0,
                    p[2].round() * 2.0,
                ]
                .map(|v| v.round() as i32);
                blocks.contains(&cell)
                    || solid
                        .iter()
                        .any(|q| q.look != Look::Block && q.touches(p, 0.0))
            })
        };
        let axis = |y: f32| camera.project([0.0, y, 0.0])[0];
        let mut sides = [(0, 0.0); 2];
        for b in posed.lights.iter().filter(|b| !hidden(b)) {
            let off = (camera.project(b.at)[0] - axis(b.at[1])) / camera.per_cell[0];
            let side = &mut sides[usize::from(off > 0.0)];
            side.0 += 1;
            side.1 += off.abs();
        }
        sides.map(|(n, sum)| (n, sum / n.max(1) as f32))
    }

    #[test]
    fn seen_in_3d_the_string_shows_as_much_on_either_side_of_the_trunk() {
        for (name, scene) in lit().into_iter().filter(|(name, _)| *name != "tiny") {
            let world = World::new(&scene, 1);
            let [(left, l), (right, r)] = shown_each_side(&world);
            // Each side weighs its bulbs by how far out they lie on the screen.
            let (left_weight, right_weight) = (left as f32 * l, right as f32 * r);
            let lean = (right_weight - left_weight) / (right_weight + left_weight);
            println!(
                "{name}: {left} shown left, {l:.2} out; {right} right, {r:.2} out; lean {lean:+.2}"
            );
            assert!(left > 0 && right > 0, "{name}: {left} left, {right} right");
            assert!(
                lean.abs() <= 0.15,
                "{name}: the lights lean {lean:+.2} to the right"
            );
        }
    }

    #[test]
    fn a_year_without_a_green_day_has_no_lights_and_rests_once_its_tree_stands() {
        let bare = format!("{HEAD}lights ffe2a0\nrow ..s..\nrow ..t..\nrow ..t..\n");
        let world = World::new(&Scene::parse(&bare).unwrap(), 1);
        assert!(world.lights.bulbs.is_empty());
        let stands = -world.timeline.standing(0.0);
        assert!(world.moving(stands - 0.01) && !world.moving(stands));
    }
}
