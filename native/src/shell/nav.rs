use nsh_core::prelude::*;

use crate::shell::{routes::Route, undo::UndoHistory};

#[derive(Default, Clone, PartialEq)]
pub struct Routes(pub Vec<Route>);

pub fn stack() -> Signal<Routes> {
    global::<Routes>()
}

pub fn depth() -> usize {
    stack().with_untracked(|routes| routes.0.len())
}

pub fn current() -> Route {
    stack()
        .with(|routes| routes.0.last().cloned())
        .unwrap_or(Route::Home)
}

fn record() {
    let current = stack().get_untracked().0;
    global::<UndoHistory>().update(|history| history.record(current));
}

pub fn open(route: Route) {
    record();
    let pages = match (route.parent(), route) {
        (Some(parent), route) => vec![parent, route],
        (None, Route::Home) => Vec::new(),
        (None, route) => vec![route],
    };
    stack().set(Routes(pages));
}

pub fn push(route: Route) {
    record();
    stack().update(|routes| {
        if !routes.0.contains(&route) {
            routes.0.push(route);
        }
    });
}

pub fn replace_top(route: Route) {
    if depth() == 0 {
        open(route);
        return;
    }
    record();
    stack().update(|routes| {
        routes.0.pop();
        routes.0.push(route);
    });
}

pub fn pop() {
    record();
    stack().update(|routes| {
        routes.0.pop();
    });
}

pub fn truncate(depth: usize) {
    let gone = stack().with_untracked(|routes| routes.0.len() > depth);
    if gone {
        record();
    }
    stack().update(|routes| routes.0.truncate(depth));
}
