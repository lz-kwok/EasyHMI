//! Tiny proleptic Gregorian calendar helpers used by the Calendar mini app.

pub const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

pub const WEEKDAYS_SHORT: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Sakamoto's algorithm, 0 = Sunday .. 6 = Saturday.
pub fn weekday(year: i32, month: u32, day: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    if month < 3 {
        y -= 1;
    }
    let w = (y + y / 4 - y / 100 + y / 400 + T[(month as usize - 1).min(11)] + day as i32)
        .rem_euclid(7);
    w as u32
}

pub fn prev_month(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

pub fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

pub fn month_title(year: i32, month: u32) -> String {
    format!("{} {}", MONTH_NAMES[(month as usize - 1).min(11)], year)
}

pub fn date_label(year: i32, month: u32, day: u32) -> String {
    format!(
        "{}, {} {} {}",
        WEEKDAYS[weekday(year, month, day) as usize],
        day,
        MONTH_NAMES[(month as usize - 1).min(11)],
        year
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn december_2026_starts_on_tuesday() {
        assert_eq!(weekday(2026, 12, 1), 2);
        assert_eq!(weekday(2026, 12, 29), 2);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
    }

    #[test]
    fn month_navigation_wraps() {
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(prev_month(2026, 1), (2025, 12));
    }
}
