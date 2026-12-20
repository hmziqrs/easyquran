use std::cell::Cell;
use std::rc::Rc;

use nsh_core::element::{SharedString, Signal};
use nsh_core::prelude::*;

pub const EVENT_LOG_MAX: usize = 100;

pub const TOPIC_APP_ERROR: &str = "app.error";
pub const TOPIC_CONFIG_SAVED: &str = "app.config";
pub const TOPIC_FIRST_RUN: &str = "app.first-run";
pub const TOPIC_TASK: &str = "app.task";

#[derive(Clone, Debug, PartialEq)]
pub struct BusEvent {
    pub id: u64,
    pub topic: SharedString,
    pub payload: SharedString,
    pub at_ms: f64,
}

impl BusEvent {
    fn new(topic: SharedString, payload: SharedString) -> Self {
        Self {
            id: crate::foundation::id::next_id(),
            topic,
            payload,
            at_ms: crate::foundation::time::now_ms(),
        }
    }
}

fn log() -> Signal<Vec<BusEvent>> {
    global::<Vec<BusEvent>>()
}

pub fn publish(topic: impl Into<SharedString>, payload: impl Into<SharedString>) {
    let event = BusEvent::new(topic.into(), payload.into());
    log().update(|log| {
        log.push(event);
        if log.len() > EVENT_LOG_MAX {
            log.remove(0);
        }
    });
}

pub fn events() -> Signal<Vec<BusEvent>> {
    log()
}

pub fn subscribe(topic: &str, on_event: impl Fn(&BusEvent) + 'static) {
    let topic = SharedString::from(topic.to_owned());
    let log = log();
    let seen = Rc::new(Cell::new(
        log.with_untracked(|log| log.last().map_or(0, |event| event.id)),
    ));
    let handler = Rc::new(on_event);
    effect(move || {
        let from = seen.get();
        let fresh = log.with(|log| {
            log.iter()
                .filter(|event| event.id > from)
                .cloned()
                .collect::<Vec<_>>()
        });
        if let Some(last) = fresh.last() {
            seen.set(last.id);
        }
        for event in &fresh {
            if event.topic == topic {
                handler(event);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_are_stable_names() {
        assert_eq!(TOPIC_APP_ERROR, "app.error");
        assert_eq!(TOPIC_CONFIG_SAVED, "app.config");
        assert_eq!(TOPIC_FIRST_RUN, "app.first-run");
        assert_eq!(TOPIC_TASK, "app.task");
    }
}
