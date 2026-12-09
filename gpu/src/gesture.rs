//! A finger tilts a scene between its 3D view and its flat one, as far as it goes, and on the tree
//! it may let snow fall instead.
//!
//! `Tilt` is how flat the view is (0 the 3D view, 1 flat): at rest at an end, held part way by a
//! finger, or settling to an end once the finger lets go. `Finger` says what a finger on the tree
//! is doing: it strays past `SLOP` before `LONG_PRESS` and it tilts the view until it lifts; it
//! stays put that long and snow falls where it is until it lifts; it lifts first and it was a tap.
//! Neither one turns into the other.

/// The share of the canvas's height a finger travels for a whole turn. Down lays the view flat,
/// up stands it up, as a map tilts.
pub const TRAVEL: f32 = 0.4;
/// Points a finger may stray and still be a tap or a long press.
pub const SLOP: f32 = 10.0;
/// Milliseconds a finger holds still before snow falls where it is.
pub const LONG_PRESS: f64 = 300.0;
/// Whole turns a second: a finger that lets go faster carries the view on the way it was going.
pub const FLING: f32 = 1.2;
/// The finger's speed as it lets go is its move over this many last milliseconds.
const RECENT: f64 = 100.0;
/// Seconds the shortest settle takes.
const SHORTEST: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Deep,
    Flat,
}

impl End {
    fn progress(self) -> f32 {
        match self {
            End::Deep => 0.0,
            End::Flat => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    /// Seconds a whole turn takes from rest.
    turn: f32,
    motion: Motion,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Resting(End),
    Held(f32),
    /// From `from` toward `to`, leaving at `speed` turns a second and coming to rest there after
    /// `secs`, from `since` on the frame clock (the next frame's, if None).
    Settling {
        from: f32,
        to: End,
        speed: f32,
        secs: f32,
        since: Option<f64>,
    },
}

impl Tilt {
    pub fn resting(end: End, turn: f32) -> Tilt {
        Tilt {
            turn,
            motion: Motion::Resting(end),
        }
    }

    /// How flat the view is at `now`; a settle that is over is at rest.
    pub fn at(&mut self, now: f64) -> f32 {
        let Motion::Settling {
            from,
            to,
            speed,
            secs,
            since,
        } = &mut self.motion
        else {
            return self.progress();
        };
        let (from, to, speed, secs) = (*from, *to, *speed, *secs);
        let k = ((now - *since.get_or_insert(now)) / 1000.0) as f32 / secs;
        if k >= 1.0 {
            self.motion = Motion::Resting(to);
            return to.progress();
        }
        // A cubic from where the finger let go, at its speed, to rest at the end.
        let (k2, k3) = (k * k, k * k * k);
        let d = to.progress() - from;
        from + d * (3.0 * k2 - 2.0 * k3) + speed * secs * (k3 - 2.0 * k2 + k)
    }

    /// Where it stood when last asked, or holds.
    fn progress(&self) -> f32 {
        match self.motion {
            Motion::Resting(end) => end.progress(),
            Motion::Held(p) => p,
            Motion::Settling { from, .. } => from,
        }
    }

    /// Whether it moves without a finger, so frames must come.
    pub fn moving(&self) -> bool {
        matches!(self.motion, Motion::Settling { .. })
    }

    pub fn held(&self) -> bool {
        matches!(self.motion, Motion::Held(_))
    }

    /// A finger takes it where it is at `now`, settling or not.
    pub fn grab(&mut self, now: f64) {
        self.motion = Motion::Held(self.at(now));
    }

    /// The finger moves it `by` of a whole turn, toward flat when positive.
    pub fn drag(&mut self, by: f32) {
        if let Motion::Held(p) = &mut self.motion {
            *p = (*p + by).clamp(0.0, 1.0);
        }
    }

    /// The finger lets go at `now` moving `speed` turns a second: the view carries on to the
    /// nearer end, or the way it was going if that is faster than `FLING`; at once for someone who
    /// would rather not watch it.
    pub fn release(&mut self, speed: f32, now: Option<f64>, reduce: bool) {
        let Motion::Held(p) = self.motion else {
            return;
        };
        let to = match speed {
            s if s >= FLING => End::Flat,
            s if s <= -FLING => End::Deep,
            _ if p >= 0.5 => End::Flat,
            _ => End::Deep,
        };
        self.go(p, to, speed, now, reduce);
    }

    /// Goes to `to` from rest, as the home rises once it draws.
    pub fn settle(&mut self, to: End, now: Option<f64>, reduce: bool) {
        let from = match now {
            Some(now) => self.at(now),
            None => self.progress(),
        };
        self.go(from, to, 0.0, now, reduce);
    }

    fn go(&mut self, from: f32, to: End, speed: f32, now: Option<f64>, reduce: bool) {
        let d = to.progress() - from;
        if reduce || d == 0.0 {
            self.motion = Motion::Resting(to);
            return;
        }
        // Only the finger's speed toward the end carries over, and no faster than the cubic can
        // take it there without passing it: then the settle is shorter.
        let toward = (speed * d.signum()).max(0.0);
        let mut secs = (self.turn * d.abs()).max(SHORTEST);
        if toward * secs > 3.0 * d.abs() {
            secs = 3.0 * d.abs() / toward;
        }
        self.motion = Motion::Settling {
            from,
            to,
            speed: toward * d.signum(),
            secs,
            since: now,
        };
    }
}

/// What a finger asks of the snow, at points on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snow {
    Nothing,
    /// A tap: a tap's worth of flakes there.
    Tap([f32; 2]),
    /// A long press: snow falls there from when it began, on the frame clock, until it lets go.
    Hold([f32; 2], f64),
    /// The long press moved there.
    Follow([f32; 2]),
    LetGo,
}

/// A finger on the tree, from its down to its lift.
#[derive(Clone, Debug, PartialEq)]
pub struct Finger {
    pub id: u32,
    down: [f32; 2],
    at: f64,
    last: [f32; 2],
    touch: Touch,
}

#[derive(Clone, Debug, PartialEq)]
enum Touch {
    Deciding,
    /// It tilts the view by its moves down the canvas, the last of which say how fast it goes.
    Tilting {
        y: f32,
        recent: Vec<(f64, f32)>,
    },
    Snowing,
}

impl Finger {
    pub fn down(id: u32, at: [f32; 2], ms: f64) -> Finger {
        Finger {
            id,
            down: at,
            at: ms,
            last: at,
            touch: Touch::Deciding,
        }
    }

    /// Whether frames must come for the long press to begin on time.
    pub fn deciding(&self) -> bool {
        self.touch == Touch::Deciding
    }

    /// No move by `now`: a finger that stayed put long enough lets snow fall.
    pub fn wait(&mut self, now: f64) -> Snow {
        if self.deciding() && now - self.at >= LONG_PRESS {
            self.touch = Touch::Snowing;
            return Snow::Hold(self.last, self.at + LONG_PRESS);
        }
        Snow::Nothing
    }

    /// It moves to `to` at `ms`, the view a whole turn for every `travel` points down.
    pub fn moved(&mut self, to: [f32; 2], ms: f64, tilt: &mut Tilt, travel: f32) -> Snow {
        let held = self.wait(ms);
        self.last = to;
        match &mut self.touch {
            Touch::Snowing if held == Snow::Nothing => Snow::Follow(to),
            Touch::Snowing => Snow::Hold(to, self.at + LONG_PRESS),
            Touch::Deciding => {
                if (to[0] - self.down[0]).hypot(to[1] - self.down[1]) > SLOP {
                    // From where it went down, so a quick first move is not lost.
                    tilt.grab(ms);
                    tilt.drag((to[1] - self.down[1]) / travel);
                    self.touch = Touch::Tilting {
                        y: to[1],
                        recent: vec![(self.at, self.down[1]), (ms, to[1])],
                    };
                }
                Snow::Nothing
            }
            Touch::Tilting { y, recent } => {
                tilt.drag((to[1] - *y) / travel);
                *y = to[1];
                recent.retain(|&(at, _)| at >= ms - RECENT);
                recent.push((ms, to[1]));
                Snow::Nothing
            }
        }
    }

    /// It lifts at `to`: a tap if it was still deciding, and the view carries on if it tilted.
    pub fn lift(
        &mut self,
        to: [f32; 2],
        ms: f64,
        tilt: &mut Tilt,
        travel: f32,
        reduce: bool,
    ) -> Snow {
        match self.moved(to, ms, tilt, travel) {
            // A long press that no frame saw begin is over as it begins: a tap's worth.
            Snow::Hold(at, _) => return Snow::Tap(at),
            _ if self.deciding() => return Snow::Tap(to),
            _ => {}
        }
        match &self.touch {
            Touch::Tilting { recent, .. } => {
                let (first, last) = (recent[0], recent[recent.len() - 1]);
                let secs = ((last.0 - first.0) / 1000.0) as f32;
                let speed = if secs > 0.0 {
                    (last.1 - first.1) / secs / travel
                } else {
                    0.0
                };
                tilt.release(speed, Some(ms), reduce);
                Snow::Nothing
            }
            _ => Snow::LetGo,
        }
    }

    /// The platform took it, or focus left: no tap, and the view settles where it is nearer.
    pub fn cancel(&mut self, ms: f64, tilt: &mut Tilt, reduce: bool) -> Snow {
        match self.touch {
            Touch::Deciding => Snow::Nothing,
            Touch::Tilting { .. } => {
                tilt.release(0.0, Some(ms), reduce);
                Snow::Nothing
            }
            Touch::Snowing => Snow::LetGo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURN: f32 = 0.8;
    /// A canvas 800 points high.
    const TRAVELS: f32 = 800.0 * TRAVEL;

    fn tilting(from: [f32; 2]) -> (Finger, Tilt) {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        let mut finger = Finger::down(1, from, 0.0);
        finger.moved([from[0], from[1] + SLOP + 1.0], 20.0, &mut tilt, TRAVELS);
        (finger, tilt)
    }

    #[test]
    fn a_drag_tilts_the_view_as_far_as_the_finger_goes_and_holds_it_there() {
        let (mut finger, mut tilt) = tilting([100.0, 100.0]);
        assert!(
            (tilt.at(20.0) - 11.0 / TRAVELS).abs() < 1e-5,
            "past the slop it follows from where the finger went down"
        );
        let y = 100.0;
        finger.moved([100.0, y + TRAVELS / 4.0], 100.0, &mut tilt, TRAVELS);
        assert!(
            (tilt.at(100.0) - 0.25).abs() < 1e-5,
            "a quarter of the travel"
        );
        assert_eq!(
            finger.wait(5000.0),
            Snow::Nothing,
            "a held tilt lets no snow fall"
        );
        assert!(
            (tilt.at(5000.0) - 0.25).abs() < 1e-5,
            "and stays where it is held"
        );
        assert!(!tilt.moving());
        finger.moved([100.0, y - TRAVELS], 5100.0, &mut tilt, TRAVELS);
        assert_eq!(tilt.at(5100.0), 0.0, "no further than the 3D view");
        finger.moved([100.0, y + 2.0 * TRAVELS], 5200.0, &mut tilt, TRAVELS);
        assert_eq!(tilt.at(5200.0), 1.0, "nor than flat");
    }

    #[test]
    fn letting_go_carries_the_view_to_the_nearer_end_or_the_way_it_was_flung() {
        // Where the view is a tenth of a second after the finger lets go, and where it rests.
        let ends = |lets_go: &dyn Fn(&mut Finger, &mut Tilt) -> f64| {
            let (mut finger, mut tilt) = tilting([0.0, 0.0]);
            let at = lets_go(&mut finger, &mut tilt);
            assert!(tilt.moving(), "it settles");
            let soon = tilt.at(at + 100.0);
            let end = tilt.at(at + 2000.0);
            assert!(!tilt.moving(), "and rests");
            (soon, end)
        };
        // Held still a while, past half way and short of it.
        let slow = |to: f32| {
            move |f: &mut Finger, t: &mut Tilt| {
                f.moved([0.0, 11.0 + to * TRAVELS], 700.0, t, TRAVELS);
                f.lift([0.0, 11.0 + to * TRAVELS], 1000.0, t, TRAVELS, false);
                1000.0
            }
        };
        let (soon, end) = ends(&slow(0.7));
        assert!(soon > 0.7 && soon < 1.0 && end == 1.0, "{soon} {end}");
        let (soon, end) = ends(&slow(0.3));
        assert!(soon < 0.3 && soon > 0.0 && end == 0.0, "{soon} {end}");
        // A fifth of the way in under a tenth of a second, then let go: on to flat.
        let (_, end) = ends(&|f, t| {
            f.moved([0.0, 11.0 + 0.2 * TRAVELS], 100.0, t, TRAVELS);
            f.lift([0.0, 11.0 + 0.2 * TRAVELS], 100.0, t, TRAVELS, false);
            100.0
        });
        assert_eq!(end, 1.0);
        // Past half way, then quickly back up a little: on to the 3D view.
        let (_, end) = ends(&|f, t| {
            f.moved([0.0, 11.0 + 0.8 * TRAVELS], 500.0, t, TRAVELS);
            f.moved([0.0, 11.0 + 0.7 * TRAVELS], 1000.0, t, TRAVELS);
            f.lift([0.0, 11.0 + 0.6 * TRAVELS], 1050.0, t, TRAVELS, false);
            1050.0
        });
        assert_eq!(end, 0.0);
    }

    #[test]
    fn the_settle_leaves_at_the_fingers_speed_and_never_passes_the_end() {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        tilt.grab(0.0);
        tilt.drag(0.6);
        tilt.release(2.0, Some(0.0), false);
        let early = tilt.at(10.0);
        assert!(((early - 0.6) / 0.01 - 2.0).abs() < 0.1, "{early}");
        let mut last = 0.6;
        for ms in (0..1000).step_by(5) {
            let p = tilt.at(ms as f64);
            assert!(p >= last && p <= 1.0, "{p} after {last}");
            last = p;
        }
        assert_eq!(last, 1.0);
        let mut fast = Tilt::resting(End::Deep, TURN);
        fast.grab(0.0);
        fast.drag(0.6);
        fast.release(20.0, Some(0.0), false);
        assert!(
            (fast.at(10.0) - 0.6) / 0.01 > 15.0,
            "a flung view is not braked"
        );
        assert!(fast.at(60.0) <= 1.0);
        assert_eq!(fast.at(61.0), 1.0, "and is there sooner");
    }

    #[test]
    fn under_reduce_motion_the_finger_still_tilts_the_view_and_letting_go_lands_at_once() {
        let (mut finger, mut tilt) = tilting([0.0, 0.0]);
        finger.moved([0.0, 0.6 * TRAVELS], 900.0, &mut tilt, TRAVELS);
        assert!((tilt.at(900.0) - 0.6).abs() < 1e-5);
        finger.lift([0.0, 0.6 * TRAVELS], 1000.0, &mut tilt, TRAVELS, true);
        assert!(!tilt.moving());
        assert_eq!(tilt.at(1000.0), 1.0);
    }

    #[test]
    fn a_finger_that_lifts_within_the_slop_before_the_long_press_is_a_tap_and_tilts_nothing() {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        let mut finger = Finger::down(1, [50.0, 60.0], 0.0);
        assert_eq!(
            finger.moved([54.0, 66.0], 80.0, &mut tilt, TRAVELS),
            Snow::Nothing
        );
        assert_eq!(finger.wait(200.0), Snow::Nothing);
        assert_eq!(
            finger.lift([54.0, 66.0], 250.0, &mut tilt, TRAVELS, false),
            Snow::Tap([54.0, 66.0])
        );
        assert_eq!(tilt.at(250.0), 0.0);
        assert!(!tilt.moving());
    }

    #[test]
    fn a_long_press_lets_snow_fall_and_follows_the_finger_without_tilting() {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        let mut finger = Finger::down(1, [50.0, 60.0], 0.0);
        assert_eq!(finger.wait(LONG_PRESS - 1.0), Snow::Nothing);
        assert_eq!(
            finger.wait(LONG_PRESS + 40.0),
            Snow::Hold([50.0, 60.0], LONG_PRESS)
        );
        assert!(!finger.deciding());
        assert_eq!(
            finger.moved([50.0, 400.0], 400.0, &mut tilt, TRAVELS),
            Snow::Follow([50.0, 400.0])
        );
        assert_eq!(tilt.at(400.0), 0.0, "a long press never tilts");
        assert_eq!(
            finger.lift([50.0, 400.0], 500.0, &mut tilt, TRAVELS, false),
            Snow::LetGo
        );
        assert_eq!(tilt.at(1500.0), 0.0);
    }

    #[test]
    fn a_long_press_no_frame_saw_still_begins_by_the_time_the_finger_moves_or_lifts() {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        let mut moved = Finger::down(1, [0.0, 0.0], 0.0);
        assert_eq!(
            moved.moved([0.0, 200.0], 400.0, &mut tilt, TRAVELS),
            Snow::Hold([0.0, 200.0], LONG_PRESS),
            "past the slop only after the long press: it snows there from then"
        );
        assert_eq!(tilt.at(400.0), 0.0);
        let mut lifted = Finger::down(1, [0.0, 0.0], 0.0);
        assert_eq!(
            lifted.lift([1.0, 1.0], 400.0, &mut tilt, TRAVELS, false),
            Snow::Tap([1.0, 1.0])
        );
    }

    #[test]
    fn a_finger_that_lifts_far_from_where_it_went_down_with_no_move_between_flicked_and_tapped_nothing(
    ) {
        let mut tilt = Tilt::resting(End::Deep, TURN);
        let mut finger = Finger::down(1, [0.0, 0.0], 0.0);
        assert_eq!(
            finger.lift([0.0, 0.3 * TRAVELS], 100.0, &mut tilt, TRAVELS, false),
            Snow::Nothing
        );
        assert_eq!(
            tilt.at(2000.0),
            1.0,
            "a third of the way in a tenth of a second"
        );
    }

    #[test]
    fn a_cancelled_tilt_settles_to_the_nearer_end_and_a_cancelled_long_press_lets_go() {
        let (mut finger, mut tilt) = tilting([0.0, 0.0]);
        finger.moved([0.0, 11.0 + 0.8 * TRAVELS], 500.0, &mut tilt, TRAVELS);
        assert_eq!(finger.cancel(600.0, &mut tilt, false), Snow::Nothing);
        assert_eq!(tilt.at(3000.0), 1.0);
        let mut snowing = Finger::down(2, [0.0, 0.0], 0.0);
        snowing.wait(LONG_PRESS);
        assert_eq!(snowing.cancel(600.0, &mut tilt, false), Snow::LetGo);
        let mut deciding = Finger::down(3, [0.0, 0.0], 0.0);
        assert_eq!(deciding.cancel(100.0, &mut tilt, false), Snow::Nothing);
    }

    #[test]
    fn a_finger_grabs_a_settling_view_where_it_is() {
        let mut tilt = Tilt::resting(End::Flat, TURN);
        tilt.settle(End::Deep, Some(0.0), false);
        let mid = tilt.at(400.0);
        assert!(mid > 0.0 && mid < 1.0);
        tilt.grab(400.0);
        assert!(tilt.held() && !tilt.moving());
        assert_eq!(tilt.at(5000.0), mid);
    }
}
