//! The tree as pieces in space, built once from the scene. Each row of the pixel tree turns about
//! the axis column: a leaf `dx` columns from it stacks `sqrt(r² - dx²)` blocks of its colour in
//! front and behind, `r` being the row's farthest cell but the star's. The flat view squashes that
//! depth, so every cell shows its nearest piece, which has the cell's colour.
//!
//! The pieces also know how they enter (`intro.rs`): a green day's square flies from the calendar
//! to its cell's front block, everything else grows in, and the days without a contribution
//! become the snow.

use crate::intro::{self, Calendar, ARC, FLIGHT, GROW, HOLD, SPREAD, TURN_FROM};
use crate::scene::{Cell, Kind, Rgb, Scene, Spot};
use crate::view::{ease_in_out_cubic, smoothstep, turn, Framing, Vec3, PITCH, YAW};

/// An ornament's ball is this many cells across, its centre this far in front of its cell's
/// front block.
const BALL: f32 = 1.2;
const BALL_OUT: f32 = 0.3;
/// The star's points reach this far beyond its cells, and it turns this far from the viewer.
const STAR_REACH: f32 = 0.7;
const STAR_FACING: f32 = YAW - 0.4;
/// How much trunk the 3D view shows below the lowest leaves, in cells.
const TRUNK_SHOWN: f32 = 2.5;
/// A snowflake is this many cells across in the 3D view, and flat, where it must lie below the
/// centres of the bottom row's boxes. It sways this far either side while it falls, once in this
/// many seconds, and lands at most this far beyond the lowest branches, in front or behind.
const FLAKE: f32 = 0.7;
const FLAKE_FLAT: f32 = 0.4;
const SNOW_BEYOND: f32 = 3.0;
const SWAY: f32 = 0.45;
const SWAY_PERIOD: f32 = 2.6;

/// Seconds into the gathering that each part of the tree starts to grow in. The trunk rises a
/// row at a time, depth fills from the front back as the camera turns, a block per `BEHIND`.
const TRUNK_FROM: f32 = 0.8;
const TRUNK_ROW: f32 = 0.12;
const FILL_FROM: f32 = TURN_FROM - 0.1;
const BEHIND: f32 = 0.04;
/// Balls pop on over `BALLS_OVER` from `BALLS_FROM`; the star spins in over `STAR_OVER`.
const BALLS_FROM: f32 = 1.9;
const BALLS_OVER: f32 = 0.5;
const STAR_FROM: f32 = 1.9;
const STAR_OVER: f32 = 0.9;
/// A day without a contribution whitens over `WHITEN` before it falls; those days leave within
/// this share of the time their flakes were given, so they are on their way by the time the
/// tree stands.
const WHITEN: f32 = 0.3;
const SNOW_HASTE: f32 = 0.3;

/// What the shader draws for a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A cube, a cell wide at size 1.
    Block,
    /// A ball in the 3D view, its cell's box when flat.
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
    pub rgb: Rgb,
}

#[derive(Default)]
pub struct Posed {
    pub blocks: Vec<Instance>,
    pub balls: Vec<Instance>,
    pub stars: Vec<Instance>,
}

/// A snowflake lands on the ground at its own place round the tree. It falls from its day's
/// square in the calendar, or from above the canvas when the year had fewer empty days.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snowflake {
    x: f32,
    z: f32,
    from: Option<(Vec3, Rgb)>,
    top: f32,
    /// Seconds into the gathering it starts to fall, and for how long.
    leave: f32,
    fall: f32,
    phase: f32,
}

/// A day that neither becomes a leaf nor snow: it fades from the calendar then.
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
    leftovers: Vec<Leftover>,
    square: f32,
    snow_rgb: Rgb,
    /// How far below the grid the 3D view's ground lies.
    ground: f32,
    pub framing: Framing,
}

impl World {
    pub fn new(scene: &Scene) -> World {
        let columns = scene.columns as f32;
        let rows = scene.rows as f32;
        let axis = scene.axis as i32;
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
            let reach = scene
                .row(row)
                .iter()
                .enumerate()
                .filter(|(_, c)| c.is_some_and(|c| c.kind != Kind::Star))
                .map(|(x, _)| (x as i32 - axis).abs())
                .max()
                .unwrap_or(0);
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
                let dx = column as i32 - axis;
                let deep = ((reach * reach - dx * dx).max(0) as f32).sqrt().floor() as i32;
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
                let column_of = |rgb: Rgb| {
                    (-deep..=deep).map(move |z| Piece {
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
                    })
                };
                match kind {
                    Kind::Leaf | Kind::Trunk => pieces.extend(column_of(rgb)),
                    Kind::Ornament => {
                        pieces.extend(column_of(fill(scene, spot).unwrap_or(rgb)));
                        front[row * scene.columns + column] = Some(pieces.len() - 1);
                        pieces.push(Piece {
                            look: Look::Ball,
                            fold: Fold::Both,
                            rgb,
                            at: [at[0], at[1], deep as f32 + BALL_OUT],
                            size: BALL,
                            below: 0.0,
                            enter: Enter::Grow {
                                from: BALLS_FROM + BALLS_OVER * scatter(pieces.len()),
                                over: GROW,
                            },
                        });
                        continue;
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
        let green = scene.days.iter().filter(|d| d.green).count();
        let leave = |k: usize| SPREAD * k as f32 / green.saturating_sub(1).max(1) as f32;
        let mut leftovers = Vec::new();
        let mut becomes_snow = vec![false; scene.days.len()];
        for f in &scene.flakes {
            if let Some(d) = f.day {
                becomes_snow[d] = true;
            }
        }
        let mut k = 0;
        for (i, day) in scene.days.iter().enumerate() {
            let at = calendar.at(day.week, day.weekday);
            if day.green {
                let fly = Enter::Fly {
                    from: at,
                    rgb: day.rgb,
                    leave: leave(k),
                };
                match day
                    .home
                    .and_then(|h| front[h.row * scene.columns + h.column])
                {
                    Some(p) => pieces[p].enter = fly,
                    None => leftovers.push(Leftover {
                        at,
                        rgb: day.rgb,
                        fade: leave(k),
                    }),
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
        let mut snow: Vec<Snowflake> = scene
            .flakes
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let from = f.day.map(|d| {
                    let day = &scene.days[d];
                    (calendar.at(day.week, day.weekday), day.rgb)
                });
                let x = from.map_or(f.column - half, |(at, _)| at[0]);
                Snowflake {
                    x,
                    z: f.depth * deep * (1.0 - (x / half).powi(2)).max(0.0).sqrt(),
                    from,
                    top: 0.0,
                    leave: match from {
                        Some(_) => WHITEN + f.delay * SNOW_HASTE,
                        None => f.delay,
                    },
                    fall: f.fall,
                    phase: i as f32 * 2.4,
                }
            })
            .collect();
        let landed = -rows / 2.0 - ground + FLAKE / 2.0;
        let framing = Framing::fit(
            columns,
            rows,
            pieces
                .iter()
                .filter(|p| p.fold != Fold::Flat)
                .map(Piece::bounds)
                .chain(snow.iter().map(|f| ([f.x, landed, f.z], [FLAKE / 2.0; 3]))),
        );
        // A flake without a day starts just above the canvas in both views, so it falls in from
        // outside.
        let r = turn(YAW, PITCH);
        for f in &mut snow {
            let above_3d = (rows / 2.0 / framing.zoom + 1.0 + framing.centre[1]
                - r[1][0] * f.x
                - r[1][2] * f.z)
                / r[1][1];
            f.top = above_3d.max(rows / 2.0 + 1.0);
        }
        World {
            columns,
            rows,
            pieces,
            snow,
            days: scene.days.len(),
            leftovers,
            square: calendar.square,
            snow_rgb: scene.snow,
            ground,
            framing,
        }
    }

    /// Seconds into the intro that the last flake lands.
    pub fn snow_ends(&self) -> f32 {
        HOLD + self
            .snow
            .iter()
            .map(|f| f.leave + f.fall)
            .fold(0.0, f32::max)
    }

    /// Every piece with the camera at `t`, 0 the 3D view and 1 flat, `s` seconds into the intro.
    pub fn pose(&self, t: f32, s: f32) -> Posed {
        let g = s - HOLD;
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
                spin: STAR_FACING,
                rgb: p.rgb,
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
                    rgb: l.rgb,
                });
            }
        }
        let flake = FLAKE + (FLAKE_FLAT - FLAKE) * t;
        let ground = -self.rows / 2.0 - self.ground * (1.0 - t) + flake / 2.0;
        for f in &self.snow {
            let falling = g - f.leave;
            let at = match f.from {
                Some((from, rgb)) if falling < 0.0 => {
                    let w = ((falling + WHITEN) / WHITEN).clamp(0.0, 1.0);
                    posed.blocks.push(Instance {
                        at: from,
                        size: self.square + (flake - self.square) * w,
                        below: 0.0,
                        spin: 0.0,
                        rgb: mix_rgb(rgb, self.snow_rgb, w),
                    });
                    continue;
                }
                None if falling < 0.0 => continue,
                _ if falling >= f.fall => [f.x, ground, f.z],
                from => {
                    let down = falling / f.fall;
                    let swing = f.phase + falling * std::f32::consts::TAU / SWAY_PERIOD;
                    let reach = SWAY * smoothstep(0.0, 0.15, down) * (1.0 - down);
                    let (start, z) = match from {
                        Some((at, _)) => (at[1], f.z * smoothstep(0.0, 0.3, down)),
                        None => (f.top, f.z),
                    };
                    [
                        f.x + reach * swing.sin(),
                        start + (ground - start) * down,
                        z + reach * (0.7 * swing).cos(),
                    ]
                }
            };
            posed.blocks.push(Instance {
                at,
                size: flake,
                below: 0.0,
                spin: 0.0,
                rgb: self.snow_rgb,
            });
        }
        posed
    }
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// A spread of 0 to 1 that looks unordered, for the `n`th of something.
fn scatter(n: usize) -> f32 {
    (n as f32 * 0.618_034).fract()
}

/// The leaf colour nearest an ornament, its row's first, which fills its cell behind the ball.
fn fill(scene: &Scene, spot: Spot) -> Option<Rgb> {
    (0..scene.rows)
        .flat_map(|row| (0..scene.columns).map(move |column| Spot { column, row }))
        .filter_map(|s| {
            scene
                .cell(s)
                .filter(|c| c.kind == Kind::Leaf)
                .map(|c| (s, c.rgb))
        })
        .min_by_key(|(s, _)| (s.row.abs_diff(spot.row), s.column.abs_diff(spot.column)))
        .map(|(_, rgb)| rgb)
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
    ((TRUNK_SHOWN + sp * (leaves - trunk) as f32) / cp - trunk_rows.len() as f32).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn an_ornament_is_one_ball_on_leaves_of_its_row() {
        let world = World::new(&scene(&["..s..", ".mlo.", "..t.."]));
        let balls: Vec<_> = world
            .pieces
            .iter()
            .filter(|p| p.look == Look::Ball)
            .collect();
        assert_eq!(balls.len(), 1);
        assert_eq!(balls[0].rgb, [0xff, 0, 0]);
        assert!(world
            .pieces
            .iter()
            .filter(|p| p.look == Look::Block)
            .all(|p| p.rgb != [0xff, 0, 0]));
        // The ornament's column is one to the right of the axis in a row that reaches 1: no depth.
        let ornament_x = 3.5 - 2.5;
        let fill: Vec<_> = world
            .pieces
            .iter()
            .filter(|p| p.look == Look::Block && p.at[0] == ornament_x)
            .collect();
        assert_eq!(fill.len(), 1);
        assert_eq!(fill[0].rgb, [0, 0xff, 0]);
    }

    #[test]
    fn the_star_is_a_star_in_3d_and_its_cells_flat() {
        let world = World::new(&scene(&["..s..", ".lll.", "..t.."]));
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
    fn snow_falls_from_above_and_lies_on_the_ground() {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow lllll\nrow ..t..\nflake 0.5 1 0 2000\nflake 4.5 -0.5 1000 1000\n";
        let world = World::new(&Scene::parse(&text).unwrap());
        assert_eq!(world.snow_ends(), HOLD + 2.0);
        let flakes = |t, g| {
            world
                .pose(t, HOLD + g)
                .blocks
                .into_iter()
                .filter(|b| b.rgb == [0xff; 3])
                .collect::<Vec<_>>()
        };
        assert_eq!(flakes(0.0, 0.5).len(), 1, "the second waits a second");
        assert!(
            flakes(0.0, 0.0)[0].at[1] > world.rows / 2.0,
            "it starts above the grid"
        );
        let landed = flakes(0.0, 2.0);
        assert_eq!(landed.len(), 2);
        for f in &landed {
            assert_eq!(f.at[1], -world.rows / 2.0 - world.ground + FLAKE / 2.0);
        }
        // Flat, it lies in the bottom row below the centres of its boxes.
        for f in flakes(1.0, 2.0) {
            assert!(f.at[1] + f.size / 2.0 < -world.rows / 2.0 + 0.5);
        }
    }

    #[test]
    fn the_trunk_reaches_below_wide_leaves() {
        let wide = scene(&[".....", "lllll", "..t.."]);
        assert!(ground(&wide) > 0.0);
        let trunk: Vec<_> = World::new(&wide)
            .pieces
            .into_iter()
            .filter(|p| p.rgb == [0x88, 0x44, 0])
            .collect();
        assert!(trunk.iter().all(|p| p.below == ground(&wide)));
    }

    /// Two weeks: a green day that becomes the top leaf, one that has no cell, an empty day that
    /// becomes a flake and one that does not.
    fn year() -> World {
        let mut text = String::from(HEAD);
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow .lll.\nrow ..t..\n";
        text += "day 0 5 l 2 3\nday 0 6 e\nday 1 0 m\nday 1 1 e\n";
        text += "flake 1 0.5 0 3000 3\n";
        World::new(&Scene::parse(&text).unwrap())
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
            done.blocks.iter().all(|b| b.rgb != [0, 0xaa, 0]),
            "the homeless day faded"
        );
        assert!(
            done.blocks.iter().all(|b| b.rgb != [0x33; 3]),
            "the empty day without a flake faded"
        );
        assert_eq!(done.blocks.iter().filter(|b| b.rgb == [0xff; 3]).count(), 1);
    }
}
