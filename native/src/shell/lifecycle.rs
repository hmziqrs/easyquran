use nsh_core::{platform::Lifecycle, prelude::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppPhase {
    #[default]
    Starting,
    Active,
    Inactive,
    Backgrounded,
}

impl AppPhase {
    pub fn name(self) -> &'static str {
        match self {
            AppPhase::Starting => "Starting",
            AppPhase::Active => "Active",
            AppPhase::Inactive => "Inactive",
            AppPhase::Backgrounded => "Backgrounded",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    BecameActive,
    ResignedActive,
    EnteredBackground,
}

impl AppEvent {
    pub fn of(lifecycle: Lifecycle) -> Self {
        match lifecycle {
            Lifecycle::Active => AppEvent::BecameActive,
            Lifecycle::Inactive => AppEvent::ResignedActive,
            Lifecycle::Background => AppEvent::EnteredBackground,
        }
    }
}

pub fn transition(phase: AppPhase, event: AppEvent) -> AppPhase {
    let _ = phase;
    match event {
        AppEvent::BecameActive => AppPhase::Active,
        AppEvent::ResignedActive => AppPhase::Inactive,
        AppEvent::EnteredBackground => AppPhase::Backgrounded,
    }
}

pub fn phase() -> Signal<AppPhase> {
    global::<AppPhase>()
}

pub fn watch() {
    effect(move || {
        let event = AppEvent::of(lifecycle());
        phase().update(|phase| *phase = transition(*phase, event));
    });
}
