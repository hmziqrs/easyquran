use nsh_core::prelude::*;

use crate::shell::{nav, routes::Route};

const LIMIT: usize = 50;

#[derive(Default, Clone, PartialEq)]
pub struct UndoHistory {
    past: Vec<Vec<Route>>,
    future: Vec<Vec<Route>>,
}

impl UndoHistory {
    pub fn record(&mut self, current: Vec<Route>) {
        self.past.push(current);
        let over = self.past.len().saturating_sub(LIMIT);
        self.past.drain(0..over);
        self.future.clear();
    }

    pub fn undo(&mut self, current: Vec<Route>) -> Option<Vec<Route>> {
        let previous = self.past.pop()?;
        self.future.push(current);
        Some(previous)
    }

    pub fn redo(&mut self, current: Vec<Route>) -> Option<Vec<Route>> {
        let next = self.future.pop()?;
        self.past.push(current);
        Some(next)
    }
}

pub fn undo() {
    let current = nav::stack().get_untracked().0;
    let mut history = global::<UndoHistory>().get_untracked();
    if let Some(previous) = history.undo(current) {
        global::<UndoHistory>().set(history);
        nav::stack().set(nav::Routes(previous));
    }
}

pub fn redo() {
    let current = nav::stack().get_untracked().0;
    let mut history = global::<UndoHistory>().get_untracked();
    if let Some(next) = history.redo(current) {
        global::<UndoHistory>().set(history);
        nav::stack().set(nav::Routes(next));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> Vec<Route> {
        vec![Route::Search]
    }

    #[test]
    fn undo_returns_to_the_recorded_state() {
        let mut history = UndoHistory::default();
        assert_eq!(history.undo(Vec::new()), None);
        history.record(steps());
        assert_eq!(history.undo(Vec::new()), Some(steps()));
        assert_eq!(history.redo(steps()), Some(Vec::new()));
    }

    #[test]
    fn the_stack_is_bounded() {
        let mut history = UndoHistory::default();
        for depth in 0..(LIMIT + 10) {
            history.record(vec![Route::YoursCard(depth.to_string())]);
        }
        assert_eq!(history.past.len(), LIMIT);
        assert_eq!(history.past[0], vec![Route::YoursCard("10".into())]);
    }
}
