//! The town clock. Every world keeps the same time, so it's the same hour on both sides of a way
//! out: a town minute is a real second and a town day is 24 real minutes, counted from the real
//! clock (nothing is saved). Routines, bedtimes, World Chat times and the night all go by it.

/// Real milliseconds in a town minute.
pub const MS_PER_MINUTE: i64 = 1000;
const MINUTES: i64 = 1440;

pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// The town's time of day (0.0..1440.0 minutes since midnight) at a real time.
pub fn minute_exact(unix_ms: i64) -> f32 {
    unix_ms.rem_euclid(MINUTES * MS_PER_MINUTE) as f32 / MS_PER_MINUTE as f32
}

/// The same to the minute (0..1440), as routines want it.
pub fn minute_of_day(unix_ms: i64) -> u16 {
    (unix_ms.rem_euclid(MINUTES * MS_PER_MINUTE) / MS_PER_MINUTE) as u16
}

pub fn weekday(unix_ms: i64) -> &'static str {
    WEEKDAYS[unix_ms.div_euclid(MINUTES * MS_PER_MINUTE).rem_euclid(7) as usize]
}

fn ease(from: f32, to: f32, x: f32) -> f32 {
    let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// How dark it is out: 0 by day, 1 at night. Light comes up from five, and goes from half past six.
pub fn darkness(minute: f32) -> f32 {
    if minute < 720.0 {
        1.0 - ease(300.0, 420.0, minute)
    } else {
        ease(1110.0, 1230.0, minute)
    }
}

/// How much of the sunrise or the sunset is in the light: 0 to 1, most at six and at seven.
pub fn low_sun(minute: f32) -> f32 {
    let near = |at: f32| (1.0 - (minute - at).abs() / 75.0).max(0.0);
    let k = near(360.0).max(near(1140.0));
    k * k * (3.0 - 2.0 * k)
}

/// What an AI is told the time is: "morning", "afternoon", "evening" or "night".
pub fn part_of_day(minute: u16) -> &'static str {
    match minute {
        300..=719 => "morning",
        720..=1049 => "afternoon",
        1050..=1229 => "evening",
        _ => "night",
    }
}

/// "19:05" as people read it off a clock: "7:05 PM". Anything else comes back as it is.
pub fn twelve_hour(hhmm: &str) -> String {
    match hhmm.split_once(':').and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m))) {
        Some((h, m)) if h < 24 => format!("{}:{} {}", (h + 11) % 12 + 1, m, if h < 12 { "AM" } else { "PM" }),
        _ => hhmm.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_24_real_minutes_and_a_week_goes_round() {
        assert_eq!(minute_of_day(0), 0);
        assert_eq!(minute_of_day(61_000), 61);
        assert_eq!(minute_of_day(24 * 60_000), 0);
        assert_eq!(minute_of_day(-1), 1439);
        assert_eq!((twelve_hour("00:05"), twelve_hour("12:30"), twelve_hour("19:05")), ("12:05 AM".into(), "12:30 PM".into(), "7:05 PM".into()));
        assert_eq!(weekday(0), "Monday");
        assert_eq!(weekday(24 * 60_000 * 6), "Sunday");
        assert_eq!(weekday(24 * 60_000 * 7), "Monday");
    }

    #[test]
    fn night_comes_and_goes_without_a_jump() {
        assert_eq!(darkness(720.0), 0.0);
        assert_eq!(darkness(0.0), 1.0);
        assert_eq!(darkness(1439.9), 1.0);
        for m in 0..1440 {
            let (a, b) = (m as f32, ((m + 1) % 1440) as f32);
            assert!((darkness(a) - darkness(b)).abs() < 0.02, "darkness jumps at {m}");
            assert!((low_sun(a) - low_sun(b)).abs() < 0.03, "the low sun jumps at {m}");
        }
        assert!(low_sun(1140.0) > 0.99 && low_sun(720.0) == 0.0 && low_sun(0.0) == 0.0);
    }
}
