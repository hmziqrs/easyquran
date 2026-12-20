use nsh_core::time;

pub fn now_ms() -> f64 {
    time::unix_ms()
}

pub fn now() -> time::Instant {
    time::now()
}

pub fn elapsed_ms(start: time::Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

pub fn format_time(ms: f64) -> String {
    let secs = (ms.max(0.0) / 1000.0).floor() as u64;
    format!(
        "{:02}:{:02}:{:02}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_wall_time() {
        assert_eq!(format_time(0.0), "00:00:00");
        assert_eq!(format_time(3_661_000.0), "01:01:01");
        assert_eq!(format_time(-5.0), "00:00:00");
    }
}
