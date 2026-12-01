//! The Android back order, in one place: the engine asks the newest modal
//! first (the palette, this prompt), then the root's listener pops pushed
//! pages, and only with nothing pushed does it ask before letting the
//! platform exit the app.

use eq_core::i18n::keys;
use nsh_base::alert_dialog;
use nsh_core::prelude::*;

use crate::{
    shell::{chrome, nav},
    stores::locale::tr,
};

/// What the shell's back press does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackStep {
    /// The top pushed page pops.
    PopPage,
    /// Nothing is pushed: the app asks before the platform exits it.
    AskExit,
    /// The ask was confirmed once: the next back is the platform's own,
    /// which exits the app (the listener declines it).
    Exit,
}

/// The decision for a stack `depth` with `exit_armed` set.
pub fn back_step(depth: usize, exit_armed: bool) -> BackStep {
    match (depth, exit_armed) {
        (1.., _) => BackStep::PopPage,
        (0, true) => BackStep::Exit,
        (0, false) => BackStep::AskExit,
    }
}

/// The exit ask is up.
#[derive(Default, Clone, PartialEq)]
pub struct PromptOpen(pub bool);

/// The exit ask is armed: the next back with nothing pushed exits.
#[derive(Default, Clone, PartialEq)]
pub struct ExitArmed(pub bool);

fn prompt() -> Signal<PromptOpen> {
    global::<PromptOpen>()
}

fn arm(on: bool) {
    global::<ExitArmed>().set(ExitArmed(on));
}

/// The root's back listener: owns every press no modal took. Returning
/// false hands the press to the platform's own back, which exits the app
/// once nothing is pushed.
pub fn install() {
    on_back_press(
        move || match back_step(nav::depth(), global::<ExitArmed>().get_untracked().0) {
            BackStep::PopPage => {
                nav::pop();
                arm(false);
                true
            }
            BackStep::AskExit => {
                ask_exit();
                true
            }
            BackStep::Exit => false,
        },
    );
}

/// The exit ask: the system's alert (Android's `AlertDialog`, the phones'
/// platform confirmation), never a card drawn over the app. One at a time:
/// a second back while it is up is the alert's own to take.
fn ask_exit() {
    if prompt().with_untracked(|open| open.0) {
        return;
    }
    prompt().set(PromptOpen(true));
    spawn(async move {
        let answer = alert_dialog()
            .title(tr(keys::NATIVE_EXIT_TITLE))
            .description(tr(keys::NATIVE_EXIT_BODY))
            .cancel("cancel", tr(keys::NATIVE_CANCEL))
            .destructive("exit", tr(keys::NATIVE_EXIT_CONFIRM))
            .show()
            .await;
        prompt().set(PromptOpen(false));
        if matches!(answer, Ok(result) if result.action.as_deref() == Some("exit")) {
            exit();
        }
    });
}

/// The ask was confirmed: arm the platform's exit and end the app.
fn exit() {
    arm(true);
    chrome::exit();
}
