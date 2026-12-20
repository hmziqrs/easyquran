use serde_json::Value;

use crate::api::types::ReminderSchedule;

pub const MINUTES_PER_DAY: i64 = 24 * 60;
const DUE_WINDOW_MIN: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleSlot {
    pub id: String,
    pub label: String,
    pub time: String,
}

impl ScheduleSlot {
    pub fn to_json(&self) -> Value {
        serde_json::json!({ "id": self.id, "label": self.label, "time": self.time })
    }
}

pub const SCHEDULE_PRESETS: [(&str, &str); 7] = [
    ("Fajr", "05:00"),
    ("Dhuhr", "12:30"),
    ("Asr", "15:30"),
    ("Maghrib", "18:00"),
    ("Isha", "19:30"),
    ("Morning", "07:00"),
    ("Evening", "17:30"),
];

pub fn minutes_from_clock(value: &str) -> Option<i64> {
    let b = value.as_bytes();
    if b.len() != 5
        || b[2] != b':'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit())
    {
        return None;
    }
    let hours: i64 = value[0..2].parse().ok()?;
    let minutes: i64 = value[3..5].parse().ok()?;
    (hours <= 23 && minutes <= 59).then_some(hours * 60 + minutes)
}

pub fn parse_time_hhmm(raw: &str) -> Option<String> {
    minutes_from_clock(raw).map(|_| raw.to_owned())
}

pub fn clock_from_minutes(minute: i64) -> String {
    let safe = minute.rem_euclid(MINUTES_PER_DAY);
    format!("{:02}:{:02}", safe / 60, safe % 60)
}

pub fn slots_of(card: &Value) -> Vec<ScheduleSlot> {
    card.get("schedule")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(ScheduleSlot {
                id: s.get("id")?.as_str()?.to_owned(),
                label: s.get("label")?.as_str()?.to_owned(),
                time: s.get("time")?.as_str()?.to_owned(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotState {
    Due(ScheduleSlot),
    Later {
        slot: ScheduleSlot,
        minutes_until: i64,
    },
}

pub fn slot_state_for(schedule: &[ScheduleSlot], now_minute: i64) -> Option<SlotState> {
    let mut due: Option<(&ScheduleSlot, i64)> = None;
    let mut next: Option<(&ScheduleSlot, i64)> = None;
    for slot in schedule {
        let Some(at) = minutes_from_clock(&slot.time) else {
            continue;
        };
        let until = (at - now_minute).rem_euclid(MINUTES_PER_DAY);
        let offset = if until <= DUE_WINDOW_MIN {
            until
        } else {
            until - MINUTES_PER_DAY
        };
        if offset >= -DUE_WINDOW_MIN {
            if due.is_none_or(|(_, o)| offset < o) {
                due = Some((slot, offset));
            }
            continue;
        }
        if next.is_none_or(|(_, u)| until < u) {
            next = Some((slot, until));
        }
    }
    if let Some((slot, _)) = due {
        return Some(SlotState::Due(slot.clone()));
    }
    next.map(|(slot, minutes_until)| SlotState::Later {
        slot: slot.clone(),
        minutes_until,
    })
}

pub const REMINDER_KIND: &str = "goal";
pub const DEFAULT_REMINDER_MINUTE: i64 = 20 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderProblem {
    BadTime,
    QuietIncomplete,
    QuietSame,
    QuietRange,
    InsideQuiet,
}

pub fn in_quiet_hours(minute: i64, start: Option<i64>, end: Option<i64>) -> bool {
    let (Some(start), Some(end)) = (start, end) else {
        return false;
    };
    if start == end {
        return false;
    }
    if start < end {
        return minute >= start && minute < end;
    }
    minute >= start || minute < end
}

fn in_day(m: i64) -> bool {
    (0..MINUTES_PER_DAY).contains(&m)
}

pub fn reminder_problem(
    reminder_minute: i64,
    quiet_start: Option<i64>,
    quiet_end: Option<i64>,
) -> Option<ReminderProblem> {
    if !in_day(reminder_minute) {
        return Some(ReminderProblem::BadTime);
    }
    let (start, end) = match (quiet_start, quiet_end) {
        (None, None) => return None,
        (Some(s), Some(e)) => (s, e),
        _ => return Some(ReminderProblem::QuietIncomplete),
    };
    if !in_day(start) || !in_day(end) {
        return Some(ReminderProblem::QuietRange);
    }
    if start == end {
        return Some(ReminderProblem::QuietSame);
    }
    in_quiet_hours(reminder_minute, quiet_start, quiet_end).then_some(ReminderProblem::InsideQuiet)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderDelivery {
    None,
    Server,
    Local(u16),
}

pub fn reminder_delivery(schedule: &ReminderSchedule, push_token: bool) -> ReminderDelivery {
    let minute = i64::from(schedule.reminder_minute);
    if !schedule.enabled
        || reminder_problem(
            minute,
            schedule.quiet_start_minute.map(i64::from),
            schedule.quiet_end_minute.map(i64::from),
        )
        .is_some()
    {
        return ReminderDelivery::None;
    }
    if push_token {
        return ReminderDelivery::Server;
    }
    ReminderDelivery::Local(u16::try_from(minute).unwrap_or(0))
}

fn reminder_zone(zone: &str) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(zone).unwrap_or_else(|_| jiff::tz::TimeZone::system())
}

pub fn next_reminder_fire(minute: u16, zone: &str, now_ms: i64) -> Option<i64> {
    let tz = reminder_zone(zone);
    let now = jiff::Timestamp::from_millisecond(now_ms).ok()?;
    let local = now.to_zoned(tz.clone());
    let hour = i8::try_from(minute / 60).ok()?;
    let minute = i8::try_from(minute % 60).ok()?;
    let time = jiff::civil::Time::new(hour, minute, 0, 0).ok()?;
    let date = local.date();
    let today = tz.to_timestamp(date.to_datetime(time)).ok()?;
    if today > now {
        return Some(today.as_millisecond());
    }
    let tomorrow = date.tomorrow().ok()?;
    tz.to_timestamp(tomorrow.to_datetime(time))
        .ok()
        .map(|at| at.as_millisecond())
}

pub fn reminder_can_fire(zone: &str, quiet: Option<(u16, u16)>, at_ms: i64, now_ms: i64) -> bool {
    if now_ms < at_ms {
        return false;
    }
    let tz = reminder_zone(zone);
    let local = |ms| {
        jiff::Timestamp::from_millisecond(ms)
            .ok()
            .map(|at| at.to_zoned(tz.clone()))
    };
    let (Some(at), Some(now)) = (local(at_ms), local(now_ms)) else {
        return false;
    };
    let now_minute = i64::from(now.hour()) * 60 + i64::from(now.minute());
    let (start, end) = quiet.unzip();
    at.date() == now.date() && !in_quiet_hours(now_minute, start.map(i64::from), end.map(i64::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: &str, time: &str) -> ScheduleSlot {
        ScheduleSlot {
            id: id.into(),
            label: id.into(),
            time: time.into(),
        }
    }

    #[test]
    fn due_window_and_midnight_wrap() {
        let s = [slot("a", "05:00"), slot("b", "23:50")];
        assert_eq!(slot_state_for(&s, 10), Some(SlotState::Due(s[1].clone())));
        assert_eq!(
            slot_state_for(&s, 180),
            Some(SlotState::Later {
                slot: s[0].clone(),
                minutes_until: 120
            })
        );
        assert_eq!(slot_state_for(&[], 0), None);
    }

    #[test]
    fn a_registered_push_token_leaves_the_reminder_to_the_server() {
        let mut s = ReminderSchedule {
            kind: REMINDER_KIND.into(),
            enabled: true,
            time_zone: "UTC".into(),
            reminder_minute: 1200,
            quiet_start_minute: None,
            quiet_end_minute: None,
            updated_at: None,
        };
        assert_eq!(reminder_delivery(&s, false), ReminderDelivery::Local(1200));
        assert_eq!(reminder_delivery(&s, true), ReminderDelivery::Server);
        s.quiet_start_minute = Some(1100);
        s.quiet_end_minute = Some(1300);
        assert_eq!(reminder_delivery(&s, false), ReminderDelivery::None);
        s.enabled = false;
        assert_eq!(reminder_delivery(&s, true), ReminderDelivery::None);
    }

    #[test]
    fn daily_fire_uses_the_schedule_zone_across_dst_and_midnight() {
        fn ms(iso: &str) -> i64 {
            iso.parse::<jiff::Timestamp>().unwrap().as_millisecond()
        }
        let zone = "America/New_York";
        let now = ms("2026-03-07T07:30:15Z");
        let next = next_reminder_fire(150, zone, now).unwrap();
        assert_eq!(next, ms("2026-03-08T07:30:00Z"));
        assert_eq!(
            next_reminder_fire(150, zone, next),
            Some(ms("2026-03-09T06:30:00Z"))
        );

        let first = ms("2026-11-01T05:30:00Z");
        assert_eq!(
            next_reminder_fire(90, zone, first),
            Some(ms("2026-11-02T06:30:00Z"))
        );
        assert!(!reminder_can_fire(zone, Some((210, 240)), next, next));
        assert!(!reminder_can_fire(
            zone,
            None,
            next,
            ms("2026-03-09T04:00:00Z")
        ));
    }

    #[test]
    fn reminder_rules() {
        assert_eq!(minutes_from_clock("07:05"), Some(425));
        assert_eq!(minutes_from_clock("24:00"), None);
        assert_eq!(clock_from_minutes(-1), "23:59");
        assert!(in_quiet_hours(23 * 60, Some(22 * 60), Some(7 * 60)));
        assert!(!in_quiet_hours(7 * 60, Some(22 * 60), Some(7 * 60)));
        assert_eq!(
            reminder_problem(23 * 60, Some(22 * 60), Some(7 * 60)),
            Some(ReminderProblem::InsideQuiet)
        );
        assert_eq!(
            reminder_problem(1200, Some(1), None),
            Some(ReminderProblem::QuietIncomplete)
        );
        assert_eq!(reminder_problem(1200, None, None), None);
    }
}
