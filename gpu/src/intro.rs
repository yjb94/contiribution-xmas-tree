//! The tree's entrance. The year's calendar holds a moment; then each green day flies to its cell
//! while the camera turns from flat to the 3D view and the rest of the tree grows in around the
//! days, and the days without a contribution turn to snow and fall. Every pose is a function of
//! the seconds since the scene arrived, so a clock that jumps lands on the right frame.

use crate::view::{ease_in_out_cubic, Vec3};

/// Seconds the calendar holds before anything moves.
pub const HOLD: f32 = 1.3;
/// Green days leave the calendar over this long, in its order, each flying for `FLIGHT`.
pub const SPREAD: f32 = 1.1;
pub const FLIGHT: f32 = 0.9;
/// How high a flight arcs, in cells.
pub const ARC: f32 = 2.5;
/// The camera turns from flat to the 3D view over `TURN` seconds from `TURN_FROM` into the
/// gathering, which ends with it.
pub const TURN_FROM: f32 = 1.4;
pub const TURN: f32 = 1.5;
pub const GATHER: f32 = TURN_FROM + TURN;
/// A piece that grows in takes this long.
pub const GROW: f32 = 0.4;

/// The calendar keeps this many cells clear at each side, and draws a day's square this share of
/// the distance between days, as GitHub does.
const MARGIN: f32 = 1.0;
const SQUARE: f32 = 0.82;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Calendar,
    Gathering,
    Tree,
}

impl Stage {
    /// The stage `s` seconds into the intro.
    pub fn at(s: f32) -> Stage {
        if s < HOLD {
            Stage::Calendar
        } else if s < HOLD + GATHER {
            Stage::Gathering
        } else {
            Stage::Tree
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Stage::Calendar => "calendar",
            Stage::Gathering => "gathering",
            Stage::Tree => "tree",
        }
    }
}

/// The camera `s` seconds into the intro, 1 flat and 0 the 3D view; none once the intro is over.
pub fn camera(s: f32) -> Option<f32> {
    (s < HOLD + GATHER)
        .then(|| 1.0 - ease_in_out_cubic(((s - HOLD - TURN_FROM) / TURN).clamp(0.0, 1.0)))
}

/// How far a piece has grown, `g` seconds into the gathering, that starts at `from` and takes
/// `over`: 0 to 1, overshooting a little on the way.
pub fn grown(g: f32, from: f32, over: f32) -> f32 {
    let x = ((g - from) / over).clamp(0.0, 1.0) - 1.0;
    let back = 1.70158;
    1.0 + (back + 1.0) * x * x * x + back * x * x
}

/// The calendar as GitHub lays it out, a column per week and Sunday on top, across the middle of
/// the canvas.
pub struct Calendar {
    pitch: f32,
    left: f32,
    top: f32,
    /// A day's square, in cells.
    pub square: f32,
}

impl Calendar {
    pub fn new(columns: f32, weeks: usize) -> Calendar {
        let pitch = (columns - 2.0 * MARGIN) / weeks.max(1) as f32;
        Calendar {
            pitch,
            left: -columns / 2.0 + MARGIN,
            top: 3.5 * pitch,
            square: pitch * SQUARE,
        }
    }

    /// The centre of a day's square.
    pub fn at(&self, week: usize, weekday: usize) -> Vec3 {
        [
            self.left + self.pitch * (week as f32 + 0.5),
            self.top - self.pitch * (weekday as f32 + 0.5),
            0.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_follow_one_clock() {
        assert_eq!(Stage::at(0.0), Stage::Calendar);
        assert_eq!(Stage::at(HOLD), Stage::Gathering);
        assert_eq!(Stage::at(HOLD + GATHER), Stage::Tree);
        assert_eq!(Stage::at(f32::INFINITY), Stage::Tree);
        assert_eq!(camera(0.0), Some(1.0));
        assert_eq!(camera(HOLD + TURN_FROM), Some(1.0));
        assert_eq!(
            camera(HOLD + GATHER - 0.0001).map(|t| t < 0.001),
            Some(true)
        );
        assert_eq!(camera(HOLD + GATHER), None);
    }

    #[test]
    fn growing_starts_at_nothing_and_ends_whole() {
        assert_eq!(grown(0.0, 1.0, 0.4), 0.0);
        assert_eq!(grown(1.4, 1.0, 0.4), 1.0);
        assert_eq!(grown(f32::INFINITY, 1.0, 0.4), 1.0);
        assert!(grown(1.3, 1.0, 0.4) > 1.0, "it overshoots on the way");
    }

    #[test]
    fn a_year_fits_across_the_canvas() {
        let calendar = Calendar::new(40.0, 53);
        let first = calendar.at(0, 0);
        let last = calendar.at(52, 6);
        assert!(
            first[0] - calendar.square / 2.0 >= -20.0 && last[0] + calendar.square / 2.0 <= 20.0
        );
        assert!(first[1] > last[1], "Sunday is on top");
        assert!(
            (first[1] + last[1]).abs() < 1e-4,
            "the weekdays centre on the canvas"
        );
    }
}
