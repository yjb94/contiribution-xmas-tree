//! The tree's entrance. The year's calendar lays itself down as the scene opens, before GitHub has
//! answered: each day's square grows in on a soft spring, in a wave from the first week to the
//! last. Once the answer is there, the green days pop on their squares in the same wave, then the
//! busiest of them pop into ornaments. Then, as the camera turns from flat to the 3D view, the
//! calendar is lifted whole overhead to lie across the top of the view as the sky (in the flat view
//! it slides up face on to lie under the bar), and the green days drop from it to their cells, the
//! lowest rows first, while the rest of the tree grows in around them. The days without a
//! contribution stay up there and let go one by one as snow. Every pose is a function of the
//! seconds since the scene opened and of when the answer came, so a clock that jumps lands on the
//! right frame.

use crate::view::{ease_in_out_cubic, Vec3};

/// The days' squares start to grow this far apart from the first to the last, and each settles
/// within `LAID` of its start.
pub const LAY_SPREAD: f32 = 0.4;
const LAID: f32 = 0.3;
/// The green days pop from this long into the intro at the soonest, `GREEN_SPREAD` apart from the
/// first to the last; the ornaments `ORNAMENT_SPREAD` apart, from `BETWEEN` after the last green
/// day began. A pop has settled `POPPED` after it began.
pub const GREENS_FROM: f32 = 0.4;
const GREEN_SPREAD: f32 = 0.4;
const ORNAMENT_SPREAD: f32 = 0.3;
const BETWEEN: f32 = 0.15;
const POPPED: f32 = 0.35;
/// The wave runs along the weeks, each weekday this many weeks behind the one above it.
const SLANT: f32 = 1.5;
/// The pop's spring: how little it is damped, so it overshoots by about a quarter, and how fast
/// it swings, in radians per second, so its first peak comes a fifth of a second in. A square laid
/// down springs more softly, overshooting by about a tenth.
const DAMPING: f32 = 0.4;
const SWING: f32 = 18.0;
const SOFT: f32 = 0.6;
const SOFT_SWING: f32 = 22.0;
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

/// The calendar keeps this share of the grid's width clear at each side, so it lies in the same
/// place on the canvas whatever the tree, which the scene does not know before GitHub answers. It
/// draws a day's square this share of the distance between days, as GitHub does.
const MARGIN: f32 = 0.025;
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

/// When each stage begins for a tree with green days or not, and ornaments or not, whose answer
/// came `answered` seconds into the intro (as it opened, unless the scene waited for it; never, for
/// the calendar alone) and whose gathering takes `gather` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    greens: bool,
    ornaments: bool,
    answered: f32,
    gather: f32,
}

impl Timeline {
    pub fn new(greens: bool, ornaments: bool, gather: f32) -> Timeline {
        Timeline {
            greens,
            ornaments,
            answered: 0.0,
            gather: gather.max(LIFT),
        }
    }

    /// The answer came `s` seconds into the intro.
    pub fn answer(&mut self, s: f32) {
        self.answered = s.max(0.0);
    }

    /// Seconds into the intro that the green days start to pop.
    fn greening(&self) -> f32 {
        self.answered.max(GREENS_FROM)
    }

    fn ornamenting(&self) -> f32 {
        self.greening() + GREEN_SPREAD + BETWEEN
    }

    /// Seconds into the intro that the gathering begins: once the last pop has settled, or the
    /// calendar has, for a year without a green day.
    fn gathers(&self) -> f32 {
        if self.ornaments {
            self.ornamenting() + ORNAMENT_SPREAD + POPPED
        } else if self.greens {
            self.greening() + GREEN_SPREAD + POPPED
        } else {
            self.answered.max(LAY_SPREAD + LAID)
        }
    }

    /// Seconds since the square `wave` (0 to 1) of the way along the year began to grow in.
    pub fn laying(&self, wave: f32, s: f32) -> f32 {
        s - LAY_SPREAD * wave
    }

    /// Seconds since the green day `wave` of the way along the year began to pop.
    pub fn greened(&self, wave: f32, s: f32) -> f32 {
        s - self.greening() - GREEN_SPREAD * wave
    }

    /// Seconds since the ornament day `wave` of the way along the year began to pop into its ball.
    pub fn popping(&self, wave: f32, s: f32) -> f32 {
        s - self.ornamenting() - ORNAMENT_SPREAD * wave
    }

    /// Seconds into the gathering, `s` seconds into the intro; negative before it begins, and for
    /// ever without an answer.
    pub fn gathering(&self, s: f32) -> f32 {
        match self.gathers() {
            from if from.is_finite() => s - from,
            _ => f32::NEG_INFINITY,
        }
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
        if self.gathering(s) >= 0.0 {
            if self.standing(s) < 0.0 {
                Stage::Gathering
            } else {
                Stage::Tree
            }
        } else if self.greens && self.answered.is_finite() && s >= self.greening() {
            Stage::Highlight
        } else {
            Stage::Calendar
        }
    }

    /// The camera, 1 flat and 0 the 3D view; none once the intro is over.
    pub fn camera(&self, s: f32) -> Option<f32> {
        (self.gathering(s) < self.gather).then(|| 1.0 - self.lifted(s))
    }
}

/// How far along the year's wave a day lies, 0 for the first week's Sunday to 1 for the last
/// week's Saturday, of `weeks`.
pub fn wave(week: usize, weekday: usize, weeks: usize) -> f32 {
    let last = (weeks.max(1) - 1) as f32 + SLANT * 6.0;
    (week as f32 + SLANT * weekday as f32) / last
}

/// A damped spring let go from 0 toward 1, `t` seconds on: it passes 1, swings back and settles.
pub fn spring(t: f32) -> f32 {
    damped(t, DAMPING, SWING)
}

/// A softer spring, for a square laid down: it overshoots a little and settles within `LAID`.
pub fn soft(t: f32) -> f32 {
    damped(t, SOFT, SOFT_SWING)
}

fn damped(t: f32, damping: f32, swing: f32) -> f32 {
    if t.is_nan() || t <= 0.0 {
        return 0.0;
    }
    if t > 5.0 {
        return 1.0;
    }
    let ring = swing * (1.0 - damping * damping).sqrt();
    let decay = (-damping * swing * t).exp();
    1.0 - decay * ((ring * t).cos() + damping * swing / ring * (ring * t).sin())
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
        let pitch = columns * (1.0 - 2.0 * MARGIN) / weeks.max(1) as f32;
        Calendar {
            pitch,
            left: -columns / 2.0 * (1.0 - 2.0 * MARGIN),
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
    fn the_stages_follow_one_clock_from_the_answer() {
        let gather = 3.5;
        let mut timeline = Timeline::new(true, true, gather);
        timeline.answer(f32::INFINITY);
        for s in [100.0, f32::INFINITY] {
            assert_eq!(
                timeline.stage(s),
                Stage::Calendar,
                "it waits for the answer"
            );
            assert_eq!(timeline.camera(s), Some(1.0));
        }
        timeline.answer(0.0);
        let after = timeline.gathers();
        assert!(
            (1.4..1.7).contains(&after),
            "the calendar and its pops take about a second and a half, not {after}"
        );
        let stages = [
            0.0,
            GREENS_FROM,
            after,
            after + gather + 0.001,
            f32::INFINITY,
        ]
        .map(|s| timeline.stage(s));
        use Stage::*;
        assert_eq!(stages, [Calendar, Highlight, Gathering, Tree, Tree]);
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
    fn a_late_answer_starts_the_pops_when_it_comes() {
        let mut timeline = Timeline::new(true, false, 3.0);
        timeline.answer(2.0);
        assert_eq!(timeline.stage(1.99), Stage::Calendar);
        assert_eq!(timeline.stage(2.0), Stage::Highlight);
        assert!(timeline.greened(0.0, 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_year_without_a_green_day_goes_from_its_calendar_to_gathering() {
        let mut timeline = Timeline::new(false, false, 3.0);
        timeline.answer(0.0);
        let after = timeline.gathers();
        assert_eq!(timeline.stage(after - 0.001), Stage::Calendar);
        assert_eq!(timeline.stage(after), Stage::Gathering);
        assert_eq!(timeline.stage(after + 3.001), Stage::Tree);
    }

    #[test]
    fn the_wave_runs_from_the_first_week_to_the_last_and_each_pop_settles_before_the_next_step() {
        let weeks = 53;
        assert_eq!(wave(0, 0, weeks), 0.0);
        assert!((wave(52, 6, weeks) - 1.0).abs() < 1e-6);
        assert!(
            wave(0, 6, weeks) < wave(10, 0, weeks),
            "a slant, not a column at a time"
        );
        assert!(wave(0, 1, weeks) > wave(0, 0, weeks));
        let mut timeline = Timeline::new(true, true, 3.0);
        timeline.answer(0.0);
        for w in [0.0, 0.5, 1.0] {
            let laid = timeline.laying(w, timeline.greening() + GREEN_SPREAD * w);
            assert!(laid >= LAID, "a square has settled before it pops green");
            let green = timeline.greened(w, timeline.ornamenting() + ORNAMENT_SPREAD * w);
            assert!(
                green >= BETWEEN,
                "and has begun its pop before its ball does"
            );
            assert!(timeline.popping(w, timeline.gathers()) >= POPPED - 1e-5);
        }
    }

    #[test]
    fn the_springs_overshoot_once_and_settle() {
        assert_eq!(spring(0.0), 0.0);
        let curve: Vec<f32> = (0..=120).map(|i| spring(i as f32 / 100.0)).collect();
        let peak = curve.iter().cloned().fold(0.0, f32::max);
        assert!((1.2..1.32).contains(&peak), "peak {peak}");
        assert!(curve[45..].iter().all(|x| (x - 1.0).abs() < 0.05));
        let curve: Vec<f32> = (0..=60).map(|i| soft(i as f32 / 100.0)).collect();
        let peak = curve.iter().cloned().fold(0.0, f32::max);
        assert!((1.05..1.15).contains(&peak), "soft peak {peak}");
        let laid = (LAID * 100.0) as usize;
        assert!(curve[laid..].iter().all(|x| (x - 1.0).abs() < 0.03));
    }

    #[test]
    fn growing_starts_at_nothing_and_ends_whole() {
        assert_eq!(grown(0.0, 1.0, 0.4), 0.0);
        assert_eq!(grown(1.4, 1.0, 0.4), 1.0);
        assert_eq!(grown(f32::INFINITY, 1.0, 0.4), 1.0);
        assert!(grown(1.3, 1.0, 0.4) > 1.0, "it overshoots on the way");
    }

    #[test]
    fn a_year_fits_across_the_canvas_at_the_same_share_of_it_whatever_the_tree() {
        for columns in [13.0, 40.0] {
            let calendar = Calendar::new(columns, 53);
            let first = calendar.at(0, 0);
            let last = calendar.at(52, 6);
            let half = columns / 2.0;
            assert!(first[0] - calendar.square / 2.0 >= -half);
            assert!(last[0] + calendar.square / 2.0 <= half);
            assert!(((first[0] - calendar.pitch / 2.0) / half + 1.0 - 2.0 * MARGIN).abs() < 1e-5);
            assert!(first[1] > last[1], "Sunday is on top");
            assert!(
                (first[1] + last[1]).abs() < 1e-4,
                "the weekdays centre on the canvas"
            );
        }
    }
}
