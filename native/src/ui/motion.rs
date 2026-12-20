use nsh_core::animation::{Easing, KeyframeTiming, MotionChannel, MotionSpec};
use nsh_core::element::Motion;
use nsh_core::prelude::*;

pub const FAST: f32 = 120.0;
pub const BASE: f32 = 180.0;
pub const SLOW: f32 = 260.0;

pub const PRESS_SCALE: f32 = 0.97;
pub const PRESS_SCALE_ICON: f32 = 0.92;

pub fn eased<S: Styled>(el: S) -> S {
    el.transition().duration(FAST).ease_out()
}

pub fn pressed<S: Styled>(s: S) -> S {
    s.scale(PRESS_SCALE)
}

pub fn pressed_icon<S: Styled>(s: S) -> S {
    s.scale(PRESS_SCALE_ICON)
}

pub fn handle() -> Motion {
    motion()
}

fn timed(ms: f32) -> MotionSpec {
    MotionSpec::new(KeyframeTiming::new(ms).easing(Easing::EaseOut))
}

pub fn acknowledge(m: &Motion) {
    let _ = m.play(timed(SLOW).values(MotionChannel::Scale, [1.0, 1.18, 1.0]));
}

pub fn release(m: &Motion) {
    let _ = m.play(timed(BASE).values(MotionChannel::Scale, [1.0, 0.88, 1.0]));
}

pub fn entering() -> Motion {
    motion().entering(
        timed(SLOW)
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(MotionChannel::TranslateY, [8.0, 0.0]),
    )
}
