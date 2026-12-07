//! Time as the history shows it. Rust's std has no time zone database, so
//! the UTC offset comes from QML (`Date.getTimezoneOffset()`).

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

const DAY: i64 = 86_400;
const WEEKDAYS: [&str; 7] =
    ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];

/// Today: "14:32"; yesterday: "ontem"; this week: the weekday; this year:
/// "20/11"; before that: "25/12/2025". `offset` is local time minus UTC.
pub fn format_when(start: i64, now: i64, offset: i64) -> String {
    let local = start + offset;
    let (day, today) = (local.div_euclid(DAY), (now + offset).div_euclid(DAY));
    match today - day {
        d if d <= 0 => format_time(local),
        1 => "ontem".to_string(),
        d if d < 7 => WEEKDAYS[weekday(day)].to_string(),
        _ => format_date(day, today),
    }
}

/// "0:42", "12:05", "1:02:03".
pub fn format_duration(secs: i64) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    match h {
        0 => format!("{m}:{s:02}"),
        _ => format!("{h}:{m:02}:{s:02}"),
    }
}

fn format_time(local: i64) -> String {
    let secs = local.rem_euclid(DAY);
    format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}

fn format_date(day: i64, today: i64) -> String {
    let (year, month, dom) = civil_from_days(day);
    let (this_year, _, _) = civil_from_days(today);
    match year == this_year {
        true => format!("{dom:02}/{month:02}"),
        false => format!("{dom:02}/{month:02}/{year}"),
    }
}

/// 0 = Sunday. 1970-01-01 was a Thursday.
fn weekday(day: i64) -> usize {
    (day + 4).rem_euclid(7) as usize
}

/// (year, month, day) from days since 1970-01-01 (Howard Hinnant's
/// civil_from_days).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dom = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, dom)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-07 15:00 in Campo Grande (UTC-4), i.e. 19:00 UTC.
    const NOW: i64 = 1_796_670_000;
    const UTC_MINUS_4: i64 = -4 * 3600;

    #[test]
    fn today_shows_the_time() {
        // 14:32 local.
        assert_eq!(format_when(1_796_668_320, NOW, UTC_MINUS_4), "14:32");
        assert_eq!(format_when(0, 0, 0), "00:00");
    }

    #[test]
    fn yesterday_follows_the_local_day_not_utc() {
        // 2026-12-06 23:59 local is already 2026-12-07 03:59 UTC.
        assert_eq!(format_when(1_796_615_940, NOW, UTC_MINUS_4), "ontem");
        assert_eq!(format_when(1_796_615_940, NOW, 0), "03:59");
    }

    #[test]
    fn this_week_shows_the_weekday() {
        // 2026-12-03 (Thursday) and 2026-12-01 (Tuesday), 10:00 local.
        assert_eq!(format_when(1_796_306_400, NOW, UTC_MINUS_4), "quinta-feira");
        assert_eq!(format_when(1_796_133_600, NOW, UTC_MINUS_4), "terça-feira");
    }

    #[test]
    fn older_shows_the_date() {
        // 2026-11-20 and 2025-12-25, 10:00 local.
        assert_eq!(format_when(1_795_183_200, NOW, UTC_MINUS_4), "20/11");
        assert_eq!(format_when(1_766_671_200, NOW, UTC_MINUS_4), "25/12/2025");
    }

    #[test]
    fn a_clock_running_late_still_shows_the_time() {
        assert_eq!(format_when(NOW + 60, NOW, 0), "19:01");
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(59), (1970, 3, 1));
        assert_eq!(civil_from_days(20_793), (2026, 12, 6));
        assert_eq!(weekday(20_793), 0);
    }

    #[test]
    fn durations() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(5), "0:05");
        assert_eq!(format_duration(62), "1:02");
        assert_eq!(format_duration(3723), "1:02:03");
        assert_eq!(format_duration(-3), "0:00");
    }
}
