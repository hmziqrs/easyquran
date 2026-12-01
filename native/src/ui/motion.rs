//! The app's motion vocabulary: one set of timings and the small press,
//! hover and attention effects every control and row shares, so feedback
//! feels the same everywhere. Motions played through [`Motion::play`]
//! land at their end without moving when the system asks for less motion;
//! style transitions here stay short color and scale changes.

use nsh_core::animation::{Easing, KeyframeTiming, MotionChannel, MotionSpec};
use nsh_core::element::Motion;
use nsh_core::prelude::*;

/// Hover and press color changes: quick enough to read as immediate.
pub const FAST: f32 = 120.0;
/// Small moves and fades (a badge appearing, a check filling in).
pub const BASE: f32 = 180.0;
/// Larger surfaces entering (a toast, a panel).
pub const SLOW: f32 = 260.0;

/// How far a pressed control shrinks: felt, not seen.
pub const PRESS_SCALE: f32 = 0.97;
/// A pressed icon-only control shrinks a little more: it is small.
pub const PRESS_SCALE_ICON: f32 = 0.92;

/// Colors and the transform ease over [`FAST`]: the hover tint and the
/// press shrink of any pressable surface. Put it on the element whose
/// `.hover`/`.active` styles change.
pub fn eased<S: Styled>(el: S) -> S {
    // One `transition()`: each `transition_*` call replaces the last.
    el.transition().duration(FAST).ease_out()
}

/// The press shrink of a control, as an `.active` refinement:
/// `.active(|s| motion::pressed(s.bg(..)))`.
pub fn pressed<S: Styled>(s: S) -> S {
    s.scale(PRESS_SCALE)
}

/// The press shrink of an icon-only control.
pub fn pressed_icon<S: Styled>(s: S) -> S {
    s.scale(PRESS_SCALE_ICON)
}

/// A motion handle for a view that should acknowledge an action (a
/// bookmark filling in, a copy succeeding): bind it with
/// `.bind_motion(&m)`, then [`acknowledge`] it from the handler.
pub fn handle() -> Motion {
    motion()
}

fn timed(ms: f32) -> MotionSpec {
    MotionSpec::new(KeyframeTiming::new(ms).easing(Easing::EaseOut))
}

/// Plays the "done" beat on `m`: the view swells a little and settles,
/// staying visible throughout.
pub fn acknowledge(m: &Motion) {
    let _ = m.play(timed(SLOW).values(MotionChannel::Scale, [1.0, 1.18, 1.0]));
}

/// Plays the "undone / removed" beat on `m`: a small dip and back (a
/// shake would read as an error).
pub fn release(m: &Motion) {
    let _ = m.play(timed(BASE).values(MotionChannel::Scale, [1.0, 0.88, 1.0]));
}

/// A view entering: a short fade up by a few points, for toasts, banners
/// and panels.
pub fn entering() -> Motion {
    motion().entering(
        timed(SLOW)
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(MotionChannel::TranslateY, [8.0, 0.0]),
    )
}
