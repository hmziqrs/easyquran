use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::element::SharedString;

pub fn next_id() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

pub fn new_id(prefix: &str) -> SharedString {
    format!(
        "{prefix}-{}-{}",
        crate::foundation::time::now_ms() as u64,
        next_id()
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_ids_increase() {
        let first = next_id();
        let second = next_id();
        assert!(second > first);
    }
}
