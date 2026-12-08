//! The tree's entrance. The year's calendar lays itself down as the scene opens, before GitHub has
//! answered: each day's square grows in on a soft spring, in a wave from the first week to the
//! last. Once it has settled and the answer is there, the green days pop on their squares one by
//! one in the year's order, then the ornament days pop into balls, a beat each, all on the calendar
//! lying still. Then, as
//! the camera turns from flat to the 3D view, the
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
/// The green days pop `BREATH` after the calendar has settled at the soonest, one at a time in the
/// year's order, a `GREEN_BEAT` apart, or closer so that they all have within `GREEN_SPREAD`. A pop
/// has settled `POPPED` after it began; so close together that its neighbours would crowd it, a
/// green day's pop is quicker, down to `QUICKEST`. The ornaments pop as the last green day comes to
/// rest, in the year's order, a `BEAT` apart, or closer so that they all have within
/// `ORNAMENT_SPREAD`. The calendar lifts only once the last of them has settled.
const BREATH: f32 = 0.1;
pub const GREENS_FROM: f32 = LAY_SPREAD + LAID + BREATH;
const GREEN_BEAT: f32 = 0.03;
const GREEN_SPREAD: f32 = 1.8;
const QUICKEST: f32 = 0.15;
const BEAT: f32 = 0.06;
const ORNAMENT_SPREAD: f32 = 0.45;
const POPPED: f32 = 0.4;
/// The wave runs along the weeks, each weekday this many weeks behind the one above it.
const SLANT: f32 = 1.5;
/// A pop's kick: how little it is damped and how fast it swings, in radians per second, so it peaks
/// a seventh of the way in, swings back a quarter as far and is still at its end. A square laid down
/// springs from nothing more softly, overshooting by about a tenth.
const DAMPING: f32 = 0.4;
const SWING: f32 = 22.0;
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

/// The calendar keeps this share of the grid's width clear at each side, 13 pt on a 390 pt phone,
/// so it lies in the same place on the canvas whatever the tree, which the scene does not know
/// before GitHub answers. It draws a day's square as GitHub does: 10 of every 13 of the distance
/// between days, its corners rounded by a fifth of its side (`crate::home::RADIUS` of the pitch).
const EDGE: f32 = 1.0 / 30.0;
pub const SQUARE: f32 = 10.0 / 13.0;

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

/// When each stage begins for a tree of so many green days and ornaments, whose answer
/// came `answered` seconds into the intro (as it opened, unless the scene waited for it; never, for
/// the calendar alone) and whose gathering takes `gather` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    greens: usize,
    ornaments: usize,
    answered: f32,
    gather: f32,
}

impl Timeline {
    pub fn new(greens: usize, ornaments: usize, gather: f32) -> Timeline {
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

    /// How far apart the green days pop, and how long each pop takes.
    fn green_beat(&self) -> f32 {
        GREEN_BEAT.min(GREEN_SPREAD / self.greens.saturating_sub(1).max(1) as f32)
    }

    pub fn green_pop(&self) -> f32 {
        (POPPED * self.green_beat() / GREEN_BEAT).clamp(QUICKEST, POPPED)
    }

    /// Seconds into the intro that the green days have popped and settled.
    fn greened_all(&self) -> f32 {
        self.greening()
            + self.green_beat() * self.greens.saturating_sub(1) as f32
            + self.green_pop()
    }

    fn ornamenting(&self) -> f32 {
        self.greened_all()
    }

    /// How far apart the ornaments pop.
    fn beat(&self) -> f32 {
        BEAT.min(ORNAMENT_SPREAD / self.ornaments.saturating_sub(1).max(1) as f32)
    }

    /// Seconds into the intro that the gathering begins: once the last pop has settled, or the
    /// calendar has, for a year without a green day.
    fn gathers(&self) -> f32 {
        if self.ornaments > 0 {
            self.ornamenting() + self.beat() * (self.ornaments - 1) as f32 + POPPED
        } else if self.greens > 0 {
            self.greened_all()
        } else {
            self.answered.max(LAY_SPREAD + LAID)
        }
    }

    /// Seconds since the square `wave` (0 to 1) of the way along the year began to grow in.
    pub fn laying(&self, wave: f32, s: f32) -> f32 {
        s - LAY_SPREAD * wave
    }

    /// Seconds since the year's `order`th green day began to pop.
    pub fn greened(&self, order: usize, s: f32) -> f32 {
        s - self.greening() - self.green_beat() * order as f32
    }

    /// Seconds since the ornament day `order` in the year began to pop into its ball.
    pub fn popping(&self, order: usize, s: f32) -> f32 {
        s - self.ornamenting() - self.beat() * order as f32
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
        } else if self.greens > 0 && self.answered.is_finite() && s >= self.greening() {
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

/// How long an ornament's pop takes.
pub const BALL_POP: f32 = POPPED;

/// How far along the year's wave a day lies, 0 for the first week's Sunday to 1 for the last
/// week's Saturday, of `weeks`.
pub fn wave(week: usize, weekday: usize, weeks: usize) -> f32 {
    let last = (weeks.max(1) - 1) as f32 + SLANT * 6.0;
    (week as f32 + SLANT * weekday as f32) / last
}

/// A pop `over` seconds long, `t` seconds on: a damped spring kicked from rest, 0 to its peak of 1,
/// back past 0 by a quarter of that and quite still again at its end.
pub fn kick(t: f32, over: f32) -> f32 {
    let t = t * POPPED / over;
    if t.is_nan() || t <= 0.0 || t >= POPPED {
        return 0.0;
    }
    let decay = DAMPING * SWING;
    let ring = SWING * (1.0 - DAMPING * DAMPING).sqrt();
    let peak = (ring / decay).atan() / ring;
    let at = |t: f32| (-decay * t).exp() * (ring * t).sin();
    let calm = ((POPPED - t) / (0.4 * POPPED)).min(1.0);
    at(t) / at(peak) * calm * calm * (3.0 - 2.0 * calm)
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

/// Where the grid lies on the canvas in its device pixels: its width, and its centre from the
/// canvas's top left. Given it, the calendar lays its squares and gaps on whole pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pixels {
    pub wide: f32,
    pub centre: [f32; 2],
}

/// The calendar as GitHub lays it out, a column per week and Sunday on top, across the middle of
/// the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calendar {
    pitch: f32,
    /// The first week's left edge and Sunday's top edge, from the grid's centre.
    left: f32,
    top: f32,
    /// A day's square, in cells.
    pub square: f32,
}

impl Calendar {
    /// The year across the grid of `columns` cells inside its edges, the last week with no gap
    /// after it. On a canvas in `pixels`, the distance between days is a whole number of pixels,
    /// as is a square, and the first square's corner lies on a pixel's.
    pub fn new(columns: f32, weeks: usize, pixels: Option<Pixels>) -> Calendar {
        let lanes = weeks.max(1) as f32 - (1.0 - SQUARE);
        let span = columns * (1.0 - 2.0 * EDGE);
        let Some(Pixels { wide, centre }) = pixels.filter(|p| p.wide > 0.0) else {
            let pitch = span / lanes;
            return Calendar {
                pitch,
                left: -span / 2.0,
                top: (7.0 - (1.0 - SQUARE)) * pitch / 2.0,
                square: pitch * SQUARE,
            };
        };
        let cell = wide / columns;
        let pitch = (span * cell / lanes).floor().max(2.0);
        let square = (pitch * SQUARE).round();
        let gap = pitch - square;
        let left = (centre[0] - (pitch * weeks as f32 - gap) / 2.0).round();
        let top = (centre[1] - (pitch * 7.0 - gap) / 2.0).round();
        Calendar {
            pitch: pitch / cell,
            left: (left - centre[0]) / cell,
            top: (centre[1] - top) / cell,
            square: square / cell,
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
            self.left + self.pitch * week as f32 + self.square / 2.0,
            self.top - self.pitch * weekday as f32 - self.square / 2.0,
            0.0,
        ]
    }

    /// The first square's top left corner, from the grid's centre in cells, up positive.
    pub fn corner(&self) -> [f32; 2] {
        [self.left, self.top]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_follow_one_clock_from_the_answer() {
        let gather = 3.5;
        let mut timeline = Timeline::new(300, 12, gather);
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
            (3.5..3.7).contains(&after),
            "a year of 300 green days and 12 ornaments lays down and pops in 3.6 s, not {after}"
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
        let mut timeline = Timeline::new(10, 0, 3.0);
        timeline.answer(2.0);
        assert_eq!(timeline.stage(1.99), Stage::Calendar);
        assert_eq!(timeline.stage(2.0), Stage::Highlight);
        assert!(timeline.greened(0, 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_year_without_a_green_day_goes_from_its_calendar_to_gathering() {
        let mut timeline = Timeline::new(0, 0, 3.0);
        timeline.answer(0.0);
        let after = timeline.gathers();
        assert_eq!(timeline.stage(after - 0.001), Stage::Calendar);
        assert_eq!(timeline.stage(after), Stage::Gathering);
        assert_eq!(timeline.stage(after + 3.001), Stage::Tree);
    }

    #[test]
    fn the_calendar_lays_down_in_a_wave_then_its_green_days_and_balls_pop_one_at_a_time() {
        let weeks = 53;
        assert_eq!(wave(0, 0, weeks), 0.0);
        assert!((wave(52, 6, weeks) - 1.0).abs() < 1e-6);
        assert!(
            wave(0, 6, weeks) < wave(10, 0, weeks),
            "a slant, not a column at a time"
        );
        assert!(wave(0, 1, weeks) > wave(0, 0, weeks));
        // The green days pop one at a time, a beat apart, once every square has settled: within
        // `GREEN_SPREAD` however many, each pop quicker as they crowd.
        for (greens, beat, pop) in [(50, 0.03, 0.4), (150, 0.0121, 0.161), (300, 0.0060, 0.15)] {
            let mut timeline = Timeline::new(greens, 0, 3.0);
            timeline.answer(0.0);
            let first = timeline.greening();
            assert!(
                timeline.laying(1.0, first) >= LAID + BREATH - 1e-5,
                "the calendar has settled before the first green day pops"
            );
            assert!(
                (timeline.green_beat() - beat).abs() < 1e-4,
                "{greens}: a beat of {}",
                timeline.green_beat()
            );
            assert!(
                (timeline.green_pop() - pop).abs() < 1e-3,
                "{greens}: a pop of {}",
                timeline.green_pop()
            );
            let last = greens - 1;
            assert!(timeline.greened(last, first + GREEN_SPREAD) >= -1e-5);
            for order in 1..greens {
                let since = timeline.greened(
                    order,
                    timeline.greening() + timeline.green_beat() * order as f32,
                );
                assert!(
                    since.abs() < 1e-4
                        && timeline.greened(order - 1, first) > timeline.greened(order, first)
                );
            }
            assert!(timeline.greened(last, timeline.gathers()) >= timeline.green_pop() - 1e-5);
        }
        for (ornaments, beat) in [(5, BEAT), (40, ORNAMENT_SPREAD / 39.0)] {
            let mut timeline = Timeline::new(100, ornaments, 3.0);
            timeline.answer(0.0);
            assert!(
                timeline.greened(99, timeline.ornamenting()) >= timeline.green_pop() - 1e-5,
                "every green day has settled before the first ball pops"
            );
            for order in 0..ornaments {
                let since = timeline.popping(order, timeline.ornamenting() + beat * order as f32);
                assert!(since.abs() < 1e-5, "one beat after the last");
                assert!(
                    timeline.popping(order, timeline.gathers()) >= POPPED - 1e-5,
                    "and settled before the calendar lifts"
                );
            }
            assert!(timeline.gathers() - timeline.ornamenting() <= ORNAMENT_SPREAD + POPPED + 1e-5);
        }
    }

    #[test]
    fn the_kick_and_the_spring_overshoot_once_and_settle() {
        assert_eq!(kick(0.0, POPPED), 0.0);
        assert_eq!(
            kick(QUICKEST, QUICKEST),
            0.0,
            "a quicker pop is still at its end"
        );
        let curve: Vec<f32> = (0..=120).map(|i| kick(i as f32 / 200.0, POPPED)).collect();
        let peak = curve.iter().cloned().fold(f32::MIN, f32::max);
        let at = curve.iter().position(|&x| x == peak).unwrap();
        assert!(
            (peak - 1.0).abs() < 0.01 && (10..=13).contains(&at),
            "a kick peaks at once: {peak} at {at}"
        );
        let back = curve.iter().cloned().fold(f32::MAX, f32::min);
        assert!((-0.4..-0.2).contains(&back), "and swings back: {back}");
        let popped = (POPPED * 200.0) as usize;
        assert!(
            curve[popped..].iter().all(|&x| x == 0.0),
            "still once popped"
        );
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
            let calendar = Calendar::new(columns, 53, None);
            let first = calendar.at(0, 0);
            let last = calendar.at(52, 6);
            let half = columns / 2.0;
            assert!(((first[0] - calendar.square / 2.0) / half + 1.0 - 2.0 * EDGE).abs() < 1e-5);
            assert!(((last[0] + calendar.square / 2.0) / half - 1.0 + 2.0 * EDGE).abs() < 1e-5);
            assert!(
                (calendar.square / calendar.pitch - SQUARE).abs() < 1e-6,
                "a 10 px square on a 13 px pitch, as GitHub"
            );
            assert!(first[1] > last[1], "Sunday is on top");
            assert!(
                (first[1] + last[1]).abs() < 1e-4,
                "the weekdays centre on the canvas"
            );
        }
    }

    #[test]
    fn on_a_canvas_its_squares_and_gaps_are_whole_pixels_as_large_as_the_width_allows() {
        // A 390 pt phone at 1, 2 and 3 pixels a point, the grid as wide, its centre 420 pt down.
        for (scale, pitch, square) in [(1.0, 6.0, 5.0), (2.0, 13.0, 10.0), (3.0, 20.0, 15.0)] {
            let wide = 390.0 * scale;
            let centre = [195.0 * scale + 0.3, 420.0 * scale + 0.6];
            let columns = 41.0;
            let cell = wide / columns;
            let calendar = Calendar::new(columns, 53, Some(Pixels { wide, centre }));
            let px = |v: f32| v * cell;
            assert!(
                (px(calendar.pitch) - pitch).abs() < 1e-3,
                "{scale}x: {}",
                px(calendar.pitch)
            );
            assert!((px(calendar.square) - square).abs() < 1e-3);
            let [left, top] = calendar.corner();
            let (x, y) = (centre[0] + px(left), centre[1] - px(top));
            assert!(
                (x - x.round()).abs() < 1e-3 && (y - y.round()).abs() < 1e-3,
                "{x}, {y}"
            );
            let right = x + px(calendar.pitch) * 52.0 + px(calendar.square);
            assert!(
                x >= 13.0 * scale && right <= wide - 13.0 * scale,
                "{x}..{right}"
            );
            assert!(
                right - x > wide - 2.0 * 13.0 * scale - 53.0,
                "short of the edges by less than a pixel a week"
            );
        }
    }
}
