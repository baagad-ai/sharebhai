pub fn ago(ms: i64, now: i64) -> String {
    let secs = ((now - ms) as f64 / 1000.0).round().max(0.0);
    if secs < 45.0 {
        "now".to_string()
    } else if secs < 3600.0 {
        format!("{} min", (secs / 60.0).round().max(1.0))
    } else if secs < 86_400.0 {
        format!("{} h", (secs / 3600.0).round())
    } else {
        format!("{} d", (secs / 86_400.0).round())
    }
}

const DAY_MS: i64 = 86_400_000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub day_number: i64,
}

pub fn civil_ms(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from((month + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * DAY_MS
        + i64::from(hour) * 3_600_000
        + i64::from(minute) * 60_000
}

pub fn wall(ms: i64, utc_offset_minutes: i32) -> Wall {
    let local = ms + i64::from(utc_offset_minutes) * 60_000;
    let day_number = local.div_euclid(DAY_MS);
    let in_day = local.rem_euclid(DAY_MS);
    let z = day_number + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    Wall {
        year,
        month,
        day,
        weekday: (day_number + 4).rem_euclid(7) as u32,
        hour: (in_day / 3_600_000) as u32,
        minute: (in_day % 3_600_000 / 60_000) as u32,
        day_number,
    }
}

pub fn day_label(
    ms: i64,
    now: i64,
    utc_offset_minutes: &dyn Fn(i64) -> i32,
    long_date: &dyn Fn(&Wall) -> String,
) -> String {
    let at = wall(ms, utc_offset_minutes(ms));
    let today = wall(now, utc_offset_minutes(now));
    match today.day_number - at.day_number {
        ..=0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ => long_date(&at),
    }
}

pub fn when_line(
    at: i64,
    now: i64,
    utc_offset_minutes: &dyn Fn(i64) -> i32,
    long_date: &dyn Fn(&Wall) -> String,
) -> String {
    let w = wall(at, utc_offset_minutes(at));
    let today = wall(now, utc_offset_minutes(now));
    let day = day_label(at, now, utc_offset_minutes, long_date);
    let head = if day == "Today" || day == "Yesterday" {
        day
    } else {
        let year = if w.year != today.year {
            format!(" {}", w.year)
        } else {
            String::new()
        };
        format!("{} {}{year}", w.day, MONTHS[w.month as usize - 1])
    };
    format!("{head}, {:02}:{:02}", w.hour, w.minute)
}

#[derive(Clone, Copy, PartialEq)]
enum Piece {
    Letters,
    Literal,
}

fn pieces(pattern: &str) -> Vec<(Piece, String)> {
    let mut out: Vec<(Piece, String)> = Vec::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            let mut quoted = String::from(c);
            for q in chars.by_ref() {
                quoted.push(q);
                if q == '\'' {
                    break;
                }
            }
            out.push((Piece::Literal, quoted));
        } else if c.is_ascii_alphabetic() {
            match out.last_mut() {
                Some((Piece::Letters, run)) if run.starts_with(c) => run.push(c),
                _ => out.push((Piece::Letters, c.to_string())),
            }
        } else {
            match out.last_mut() {
                Some((Piece::Literal, run)) if !run.starts_with('\'') => run.push(c),
                _ => out.push((Piece::Literal, c.to_string())),
            }
        }
    }
    out
}

pub fn without_year(pattern: &str) -> String {
    let parts = pieces(pattern);
    let Some(at) = parts
        .iter()
        .position(|(kind, text)| *kind == Piece::Letters && text.starts_with('y'))
    else {
        return pattern.to_string();
    };
    let trailing = parts[at + 1..]
        .iter()
        .all(|(kind, _)| *kind == Piece::Literal);
    let (from, to) = if trailing {
        let back = parts[..at]
            .iter()
            .rev()
            .take_while(|(kind, _)| *kind == Piece::Literal)
            .count();
        (at - back, parts.len())
    } else {
        let ahead = parts[at + 1..]
            .iter()
            .take_while(|(kind, _)| *kind == Piece::Literal)
            .count();
        (at, at + 1 + ahead)
    };
    parts[..from]
        .iter()
        .chain(&parts[to..])
        .map(|(_, text)| text.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Parts {
        y: i64,
        mo: u32,
        d: u32,
        h: u32,
        mi: u32,
    }

    fn utc_ms(p: &Parts) -> i64 {
        civil_ms(p.y, p.mo, p.d, p.h, p.mi)
    }

    fn en_long_date(w: &Wall) -> String {
        const WEEKDAYS: [&str; 7] = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        const MONTHS: [&str; 12] = [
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
        format!(
            "{}, {} {}",
            WEEKDAYS[w.weekday as usize],
            MONTHS[w.month as usize - 1],
            w.day
        )
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/time.json"),
            |f, a| match f {
                "ago" => out(ago(arg(a, 0), arg(a, 1))),
                "dayLabel" => out(day_label(
                    utc_ms(&arg::<Parts>(a, 0)),
                    utc_ms(&arg::<Parts>(a, 1)),
                    &|_| 0,
                    &en_long_date,
                )),
                "whenLine" => out(when_line(
                    utc_ms(&arg::<Parts>(a, 0)),
                    utc_ms(&arg::<Parts>(a, 1)),
                    &|_| 0,
                    &en_long_date,
                )),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 28);
    }

    #[test]
    fn the_wall_clock_breaks_an_instant_into_local_parts() {
        let w = wall(1_800_000_000_000, 0);
        assert_eq!((w.year, w.month, w.day, w.weekday), (2027, 1, 15, 5));
        assert_eq!((w.hour, w.minute), (8, 0));
        let ist = wall(1_800_000_000_000, 330);
        assert_eq!((ist.day, ist.hour, ist.minute), (15, 13, 30));
        let epoch = wall(0, 0);
        assert_eq!(
            (epoch.year, epoch.month, epoch.day, epoch.weekday),
            (1970, 1, 1, 4)
        );
        let before = wall(-1, 0);
        assert_eq!(
            (before.year, before.month, before.day, before.hour),
            (1969, 12, 31, 23)
        );
    }

    #[test]
    fn the_day_follows_the_local_offset_of_each_instant() {
        let at = utc_ms(&Parts {
            y: 2026,
            mo: 12,
            d: 10,
            h: 20,
            mi: 0,
        });
        let now = utc_ms(&Parts {
            y: 2026,
            mo: 12,
            d: 10,
            h: 21,
            mi: 0,
        });
        assert_eq!(day_label(at, now, &|_| 0, &en_long_date), "Today");
        assert_eq!(
            day_label(at, now, &|ms| if ms == at { 0 } else { 330 }, &en_long_date),
            "Yesterday"
        );
    }

    #[test]
    fn a_long_date_pattern_loses_its_year_and_the_separator_next_to_it() {
        assert_eq!(without_year("dddd, MMMM d, yyyy"), "dddd, MMMM d");
        assert_eq!(without_year("dddd, d MMMM yyyy"), "dddd, d MMMM");
        assert_eq!(
            without_year("dddd, d 'de' MMMM 'de' yyyy"),
            "dddd, d 'de' MMMM"
        );
        assert_eq!(without_year("yyyy'年'M'月'd'日'dddd"), "M'月'd'日'dddd");
        assert_eq!(without_year("dddd, d MMMM"), "dddd, d MMMM");
    }
}
