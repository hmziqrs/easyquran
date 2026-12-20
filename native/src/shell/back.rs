use eq_core::i18n::keys;
use nsh_base::alert_dialog;
use nsh_core::prelude::*;

use crate::{
    shell::{chrome, nav},
    stores::locale::tr,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackStep {
    PopPage,
    AskExit,
    Exit,
}

pub fn back_step(depth: usize, exit_armed: bool) -> BackStep {
    match (depth, exit_armed) {
        (1.., _) => BackStep::PopPage,
        (0, true) => BackStep::Exit,
        (0, false) => BackStep::AskExit,
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct PromptOpen(pub bool);

#[derive(Default, Clone, PartialEq)]
pub struct ExitArmed(pub bool);

fn prompt() -> Signal<PromptOpen> {
    global::<PromptOpen>()
}

fn arm(on: bool) {
    global::<ExitArmed>().set(ExitArmed(on));
}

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

fn exit() {
    arm(true);
    chrome::exit();
}
