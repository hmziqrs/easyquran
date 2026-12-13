use nsh_core::time;

pub fn now_ms() -> f64 {
    time::unix_ms()
}
