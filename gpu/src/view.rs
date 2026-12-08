//! The scene's two views and the turn between them. The 3D view looks down at the tree from its
//! front right; the flat view looks straight at the grid, each cell on its own box of the grid.
//! World units are cells: x to the right, y up, z toward the viewer, from the grid's centre.

pub type Vec3 = [f32; 3];

pub const YAW: f32 = 0.62;
pub const PITCH: f32 = 0.42;
/// Cells kept clear beside and below the tree in the 3D view, and above it.
const SIDE: f32 = 1.0;
const ABOVE: f32 = 2.0;
/// The share of depth the flat view keeps for ordering only, so what was nearer still covers.
const KEPT_DEPTH: f32 = 0.02;
const CLIP_PER_CELL: f32 = 0.01;

/// A turn about the vertical axis by `yaw`, which brings the right side round, then a tilt by
/// `pitch` that shows the tops: the rows of the matrix taking world to view.
pub fn turn(yaw: f32, pitch: f32) -> [[f32; 3]; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    [
        [cy, 0.0, -sy],
        [-sp * sy, cp, -sp * cy],
        [cp * sy, sp, cp * cy],
    ]
}

/// Where the 3D view centres and how much it zooms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    pub centre: [f32; 2],
    pub zoom: f32,
}

impl Framing {
    /// Boxes (centre, half size) seen from the 3D view, as large as the flat view draws the grid,
    /// smaller if they would not fit, standing on the canvas's bottom edge.
    pub fn fit(columns: f32, rows: f32, boxes: impl Iterator<Item = (Vec3, Vec3)>) -> Framing {
        let r = turn(YAW, PITCH);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (c, h) in boxes {
            for k in 0..2 {
                let v = r[k][0] * c[0] + r[k][1] * c[1] + r[k][2] * c[2];
                let reach = r[k][0].abs() * h[0] + r[k][1].abs() * h[1] + r[k][2].abs() * h[2];
                lo[k] = lo[k].min(v - reach);
                hi[k] = hi[k].max(v + reach);
            }
        }
        if lo[0] > hi[0] {
            return Framing {
                centre: [0.0; 2],
                zoom: 1.0,
            };
        }
        let zoom = 1f32
            .min((columns - 2.0 * SIDE) / (hi[0] - lo[0]))
            .min((rows - SIDE - ABOVE) / (hi[1] - lo[1]));
        Framing {
            centre: [(lo[0] + hi[0]) / 2.0, lo[1] + (rows / 2.0 - SIDE) / zoom],
            zoom,
        }
    }
}

/// The camera at `t`, 0 the 3D view and 1 flat.
pub struct Camera {
    /// World to clip, as a matrix's columns.
    pub matrix: [[f32; 4]; 4],
    /// Clip units per cell across and up the canvas, and in depth toward the eye.
    pub per_cell: [f32; 3],
}

impl Camera {
    pub fn at(framing: Framing, columns: f32, rows: f32, t: f32) -> Camera {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let r = turn(mix(YAW, 0.0), mix(PITCH, 0.0));
        let squash = 1.0 - t;
        let zoom = mix(framing.zoom, 1.0);
        let centre = [mix(framing.centre[0], 0.0), mix(framing.centre[1], 0.0)];
        let across = zoom / (columns / 2.0);
        let up = zoom / (rows / 2.0);
        let depth = CLIP_PER_CELL * squash.max(KEPT_DEPTH);
        // Rows of world to clip: turn, squash depth, frame; near is small depth.
        let x = [
            r[0][0] * across,
            r[0][1] * across,
            r[0][2] * squash * across,
        ];
        let y = [r[1][0] * up, r[1][1] * up, r[1][2] * squash * up];
        let z = [
            -CLIP_PER_CELL * r[2][0],
            -CLIP_PER_CELL * r[2][1],
            -depth * r[2][2],
        ];
        Camera {
            matrix: [
                [x[0], y[0], z[0], 0.0],
                [x[1], y[1], z[1], 0.0],
                [x[2], y[2], z[2], 0.0],
                [-centre[0] * across, -centre[1] * up, 0.5, 1.0],
            ],
            per_cell: [across, up, depth],
        }
    }

    /// Where a point lands on the canvas, in clip units across and up.
    pub fn project(&self, p: Vec3) -> [f32; 2] {
        let m = &self.matrix;
        [0, 1].map(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
    }

    /// The point at depth `z` that lands on the canvas at `clip`.
    pub fn unproject(&self, clip: [f32; 2], z: f32) -> Vec3 {
        let m = &self.matrix;
        let b = [0, 1].map(|r| clip[r] - m[2][r] * z - m[3][r]);
        let det = m[0][0] * m[1][1] - m[1][0] * m[0][1];
        [
            (b[0] * m[1][1] - m[1][0] * b[1]) / det,
            (m[0][0] * b[1] - m[0][1] * b[0]) / det,
            z,
        ]
    }
}

/// `v` turned about the vertical by `spin`, then tipped by `tilt[1]` about the level axis `tilt[0]`
/// radians round from across, as the shader turns a block.
pub fn turning(spin: f32, [axis, tip]: [f32; 2], v: Vec3) -> Vec3 {
    let (s, c) = spin.sin_cos();
    let v = [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]];
    let a = [axis.cos(), 0.0, axis.sin()];
    let (s, c) = tip.sin_cos();
    let cross = [
        a[1] * v[2] - a[2] * v[1],
        a[2] * v[0] - a[0] * v[2],
        a[0] * v[1] - a[1] * v[0],
    ];
    let along = a[0] * v[0] + a[1] * v[1] + a[2] * v[2];
    [0, 1, 2].map(|i| v[i] * c + cross[i] * s + a[i] * along * (1.0 - c))
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn smoothstep(from: f32, to: f32, t: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
