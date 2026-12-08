//! The tree's entrance. The year's calendar holds a moment; then its biggest days pop one by one
//! into ornaments where they lie; then, as the camera turns from flat to the 3D view, the calendar
//! is lifted whole overhead to lie across the top of the view as the sky, and the green days drop
//! from it to their cells, the lowest rows first, while the rest of the tree grows in around them.
//! The days without a contribution stay up there and let go one by one as snow. Every pose is a
//! function of the seconds since the scene arrived, so a clock that jumps lands on the right frame.

use crate::view::{ease_in_out_cubic, Vec3};

/// Seconds the calendar holds before anything moves.
pub const HOLD: f32 = 1.3;
/// The highlight lasts this long however many ornaments pop: the first pops `POP_FROM` in, the
/// last `POP_SPREAD` after it, the rest evenly between, and each has settled before it ends.
pub const HIGHLIGHT: f32 = 1.2;
const POP_FROM: f32 = 0.1;
const POP_SPREAD: f32 = 0.6;
/// The pop's spring: how little it is damped, so it overshoots by about a quarter, and how fast
/// it swings, in radians per second, so its first peak comes a fifth of a second in.
const DAMPING: f32 = 0.4;
const SWING: f32 = 18.0;
/// The camera turns from flat to the 3D view, and the calendar rises into the sky with it, over the
/// first `LIFT` seconds of the gathering. The snow's clock starts then.
pub const LIFT: f32 = 1.6;
/// The green days drop from the sky over `SPREAD` after it lies still, a row at a time from the
/// lowest, each up to `STAGGER` later than its row, and each takes `FALL` to reach its cell.
pub const SPREAD: f32 = 1.3;
pub const STAGGER: f32 = 0.25;
pub const FALL: f32 = 0.7;
/// A piece that grows in takes this long.
pub const GROW: f32 = 0.4;

/// The calendar keeps this many cells clear at each side, and draws a day's square this share of
/// the distance between days, as GitHub does.
const MARGIN: f32 = 1.0;
const SQUARE: f32 = 0.82;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Calendar,
    Highlight,
    Gathering,
    Tree,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Calendar => "calendar",
            Stage::Highlight => "highlight",
            Stage::Gathering => "gathering",
            Stage::Tree => "tree",
        }
    }
}

/// When each stage begins for a tree with so many ornaments, whose gathering takes `gather`
/// seconds; one without any ornament skips the highlight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    ornaments: usize,
    highlight: f32,
    gather: f32,
}

impl Timeline {
    pub fn new(ornaments: usize, gather: f32) -> Timeline {
        Timeline {
            ornaments,
            highlight: if ornaments > 0 { HIGHLIGHT } else { 0.0 },
            gather: gather.max(LIFT),
        }
    }

    /// Seconds into the gathering, `s` seconds into the intro; negative before it begins.
    pub fn gathering(&self, s: f32) -> f32 {
        s - HOLD - self.highlight
    }

    /// Seconds since the tree stood.
    pub fn standing(&self, s: f32) -> f32 {
        self.gathering(s) - self.gather
    }

    /// Seconds on the snow's clock, which starts when the sky lies still.
    pub fn snowing(&self, s: f32) -> f32 {
        self.gathering(s) - LIFT
    }

    /// How far the calendar has risen into the sky, 0 to 1, as the camera turns.
    pub fn lifted(&self, s: f32) -> f32 {
        ease_in_out_cubic((self.gathering(s) / LIFT).clamp(0.0, 1.0))
    }

    pub fn stage(&self, s: f32) -> Stage {
        if s < HOLD {
            Stage::Calendar
        } else if self.gathering(s) < 0.0 {
            Stage::Highlight
        } else if self.standing(s) < 0.0 {
            Stage::Gathering
        } else {
            Stage::Tree
        }
    }

    /// The camera, 1 flat and 0 the 3D view; none once the intro is over.
    pub fn camera(&self, s: f32) -> Option<f32> {
        (self.gathering(s) < self.gather).then(|| 1.0 - self.lifted(s))
    }

    /// Seconds since the `k`th ornament, counted in the order of the year, began to pop.
    pub fn popping(&self, k: usize, s: f32) -> f32 {
        let share = match self.ornaments {
            0 | 1 => 0.5,
            n => k as f32 / (n - 1) as f32,
        };
        s - HOLD - POP_FROM - POP_SPREAD * share
    }
}

/// A damped spring let go from 0 toward 1, `t` seconds on: it passes 1, swings back and settles.
pub fn spring(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let swing = SWING * (1.0 - DAMPING * DAMPING).sqrt();
    let decay = (-DAMPING * SWING * t).exp();
    1.0 - decay * ((swing * t).cos() + DAMPING * SWING / swing * (swing * t).sin())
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

    /// How far the calendar reaches from its centre across and up, to the outer edges of its weeks
    /// and weekdays.
    pub fn half(&self) -> [f32; 2] {
        [-self.left, self.top]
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
        let gather = 3.5;
        let timeline = Timeline::new(3, gather);
        let stages = [
            0.0,
            HOLD,
            HOLD + HIGHLIGHT,
            HOLD + HIGHLIGHT + gather + 0.001,
            f32::INFINITY,
        ]
        .map(|s| timeline.stage(s));
        use Stage::*;
        assert_eq!(stages, [Calendar, Highlight, Gathering, Tree, Tree]);
        let after = HOLD + HIGHLIGHT;
        assert_eq!(timeline.camera(0.0), Some(1.0));
        assert_eq!(timeline.camera(after), Some(1.0));
        assert!(
            timeline.camera(after + LIFT).unwrap() < 1e-4,
            "turned as the sky lies still"
        );
        assert!(timeline.lifted(after + LIFT) > 1.0 - 1e-4);
        assert!(
            timeline.snowing(after + LIFT).abs() < 1e-4,
            "the snow's clock starts then"
        );
        assert_eq!(timeline.camera(after + gather - 0.001), Some(0.0));
        assert_eq!(timeline.camera(after + gather + 0.001), None);
    }

    #[test]
    fn a_tree_without_ornaments_has_no_highlight() {
        let timeline = Timeline::new(0, 3.0);
        assert_eq!(timeline.stage(HOLD), Stage::Gathering);
        assert_eq!(timeline.stage(HOLD + 3.001), Stage::Tree);
    }

    #[test]
    fn the_ornaments_pop_in_turn_and_settle_within_the_highlight() {
        for n in [1, 2, 18] {
            let timeline = Timeline::new(n, 3.0);
            let starts: Vec<f32> = (0..n).map(|k| -timeline.popping(k, HOLD)).collect();
            assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
            assert!(starts.iter().all(|&s| s > 0.0 && s + 0.45 < HIGHLIGHT));
        }
    }

    #[test]
    fn the_spring_overshoots_once_and_settles() {
        assert_eq!(spring(0.0), 0.0);
        let curve: Vec<f32> = (0..=120).map(|i| spring(i as f32 / 100.0)).collect();
        let peak = curve.iter().cloned().fold(0.0, f32::max);
        assert!((1.2..1.32).contains(&peak), "peak {peak}");
        assert!(curve[45..].iter().all(|x| (x - 1.0).abs() < 0.05));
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
