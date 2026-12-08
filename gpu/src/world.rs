//! The tree as pieces in space, built once from the scene. Each row of the pixel tree turns about
//! the axis column: a leaf `dx` columns from it stacks `sqrt(r² - dx²)` blocks of its colour in
//! front and behind, `r` being the row's farthest leaf. The flat view squashes that depth, so every
//! cell shows its nearest piece, which has the cell's colour.

use crate::scene::{Cell, Kind, Rgb, Scene, Spot};
use crate::view::{smoothstep, turn, Framing, Vec3, PITCH, YAW};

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub look: Look,
    pub fold: Fold,
    pub rgb: Rgb,
    pub at: Vec3,
    pub size: f32,
    /// Cells the piece reaches below its cell in the 3D view.
    pub below: f32,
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

/// A snowflake falls from above the canvas onto the ground, at its own place round the tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snowflake {
    x: f32,
    z: f32,
    top: f32,
    delay: f32,
    fall: f32,
    phase: f32,
}

pub struct World {
    pub columns: f32,
    pub rows: f32,
    pub pieces: Vec<Piece>,
    pub snow: Vec<Snowflake>,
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
        let mut pieces = Vec::new();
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
                let column_of = |rgb: Rgb| {
                    (-deep..=deep).map(move |z| Piece {
                        look: Look::Block,
                        fold: Fold::Both,
                        rgb,
                        at: [at[0], at[1], z as f32],
                        size: 1.0,
                        below,
                    })
                };
                match kind {
                    Kind::Leaf | Kind::Trunk => pieces.extend(column_of(rgb)),
                    Kind::Ornament => {
                        pieces.extend(column_of(fill(scene, spot).unwrap_or(rgb)));
                        pieces.push(Piece {
                            look: Look::Ball,
                            fold: Fold::Both,
                            rgb,
                            at: [at[0], at[1], deep as f32 + BALL_OUT],
                            size: BALL,
                            below: 0.0,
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
                        });
                    }
                }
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
            });
        }
        // The snow lies in an ellipse as wide as the grid and as deep as the tree is wide.
        let half = columns / 2.0;
        let deep = widest(scene) as f32 + SNOW_BEYOND;
        let mut snow: Vec<Snowflake> = scene
            .flakes
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let x = f.column - columns / 2.0;
                Snowflake {
                    x,
                    z: f.depth * deep * (1.0 - (x / half).powi(2)).max(0.0).sqrt(),
                    top: 0.0,
                    delay: f.delay,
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
        // Each flake starts just above the canvas in both views, so it falls in from outside.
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
            snow_rgb: scene.snow,
            ground,
            framing,
        }
    }

    /// Seconds after the snow begins that the last flake lands.
    pub fn snow_ends(&self) -> f32 {
        self.snow
            .iter()
            .map(|f| f.delay + f.fall)
            .fold(0.0, f32::max)
    }

    /// Every piece at `t`, 0 the 3D view and 1 flat, `snow` seconds after the snow began.
    pub fn pose(&self, t: f32, snow: f32) -> Posed {
        let flat = smoothstep(0.2, 0.8, t);
        let mut posed = Posed::default();
        let flake = FLAKE + (FLAKE_FLAT - FLAKE) * t;
        let ground = -self.rows / 2.0 - self.ground * (1.0 - t) + flake / 2.0;
        for f in &self.snow {
            let falling = snow - f.delay;
            if falling < 0.0 {
                continue;
            }
            let down = (falling / f.fall).min(1.0);
            let at = if down < 1.0 {
                let swing = f.phase + falling * std::f32::consts::TAU / SWAY_PERIOD;
                let reach = SWAY * (1.0 - down);
                [
                    f.x + reach * swing.sin(),
                    f.top + (ground - f.top) * down,
                    f.z + reach * (0.7 * swing).cos(),
                ]
            } else {
                [f.x, ground, f.z]
            };
            posed.blocks.push(Instance {
                at,
                size: flake,
                below: 0.0,
                spin: 0.0,
                rgb: self.snow_rgb,
            });
        }
        for p in &self.pieces {
            let grown = match p.fold {
                Fold::Both => 1.0,
                Fold::Deep => 1.0 - flat,
                Fold::Flat => flat,
            };
            if grown <= 0.0 {
                continue;
            }
            let instance = Instance {
                at: p.at,
                size: p.size * grown,
                below: p.below,
                spin: STAR_FACING,
                rgb: p.rgb,
            };
            match p.look {
                Look::Block => posed.blocks.push(instance),
                Look::Ball => posed.balls.push(instance),
                Look::Star => posed.stars.push(instance),
            }
        }
        posed
    }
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

    fn scene(rows: &[&str]) -> Scene {
        let mut text = String::from(
            "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\npaint m leaf 00aa00\npaint o ornament ff0000\npaint s star ffff00\npaint t trunk 884400\n",
        );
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
        let deep = world.pose(0.0, 0.0);
        assert_eq!(deep.stars.len(), 1);
        assert!(deep.blocks.iter().all(|b| b.rgb != [0xff, 0xff, 0]));
        let flat = world.pose(1.0, 0.0);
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
        let mut text = String::from(
            "sky 000000\nsnow ffffff\naxis 2\npaint l leaf 00ff00\npaint t trunk 884400\n",
        );
        text += "row .....\nrow .....\nrow .....\nrow ..l..\nrow lllll\nrow ..t..\nflake 0.5 1 0 2000\nflake 4.5 -0.5 1000 1000\n";
        let world = World::new(&Scene::parse(&text).unwrap());
        assert_eq!(world.snow_ends(), 2.0);
        let flakes = |t, s| {
            world
                .pose(t, s)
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
}
