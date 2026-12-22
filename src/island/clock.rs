use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    DATE_LONGDATE, ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetLocaleInfoEx, LOCALE_SLONGDATE,
};
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTimeEx;
use windows::core::PCWSTR;

use super::time::{Wall, wall, without_year};

const FIRST_YEAR: i64 = 1601;
const LAST_YEAR: i64 = 30_827;

fn system_time(w: &Wall) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: w.year as u16,
        wMonth: w.month as u16,
        wDayOfWeek: w.weekday as u16,
        wDay: w.day as u16,
        wHour: w.hour as u16,
        wMinute: w.minute as u16,
        wSecond: 0,
        wMilliseconds: 0,
    }
}

pub fn utc_offset_minutes(ms: i64) -> i32 {
    let utc = wall(ms, 0);
    if !(FIRST_YEAR..=LAST_YEAR).contains(&utc.year) {
        return 0;
    }
    let from = system_time(&utc);
    let mut to = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &from, &mut to) }.is_err() {
        return 0;
    }
    let days = days_between(&from, &to);
    let minutes = |t: &SYSTEMTIME| i64::from(t.wHour) * 60 + i64::from(t.wMinute);
    (days * 1440 + minutes(&to) - minutes(&from)) as i32
}

fn days_between(from: &SYSTEMTIME, to: &SYSTEMTIME) -> i64 {
    let day = |t: &SYSTEMTIME| {
        let at = wall(
            super::time::civil_ms(
                i64::from(t.wYear),
                u32::from(t.wMonth),
                u32::from(t.wDay),
                0,
                0,
            ),
            0,
        );
        at.day_number
    };
    day(to) - day(from)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text_of(buffer: &[u16], written: i32) -> Option<String> {
    let len = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(&buffer[..len]))
}

fn long_date_pattern() -> Option<String> {
    let mut buffer = [0u16; 128];
    let written = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SLONGDATE, Some(&mut buffer)) };
    text_of(&buffer, written)
}

pub fn long_date(w: &Wall) -> String {
    let date = system_time(w);
    let pattern = long_date_pattern().map(|p| wide(&without_year(&p)));
    let (flags, format) = match &pattern {
        Some(p) => (ENUM_DATE_FORMATS_FLAGS(0), PCWSTR(p.as_ptr())),
        None => (DATE_LONGDATE, PCWSTR::null()),
    };
    let mut buffer = [0u16; 128];
    let written = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            flags,
            Some(&date),
            format,
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    text_of(&buffer, written).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::time::{day_label, when_line};

    #[test]
    fn the_runtime_formatter_names_a_fixed_date() {
        let w = wall(1_796_990_400_000, 0);
        let text = long_date(&w);
        assert!(!text.is_empty());
        assert!(text.contains(&w.day.to_string()), "{text}");
        assert!(!text.contains(&w.year.to_string()), "{text}");
    }

    #[test]
    fn the_offset_is_a_sane_whole_number_of_minutes() {
        let summer = utc_offset_minutes(1_783_000_000_000);
        let winter = utc_offset_minutes(1_796_990_400_000);
        assert!((-14 * 60..=14 * 60).contains(&summer), "{summer}");
        assert!((-14 * 60..=14 * 60).contains(&winter), "{winter}");
        assert_eq!(utc_offset_minutes(i64::MIN / 4), 0);
    }

    #[test]
    fn the_runtime_providers_drive_the_day_labels() {
        let now = 1_796_990_400_000;
        assert_eq!(
            day_label(now, now, &utc_offset_minutes, &long_date),
            "Today"
        );
        let line = when_line(now - 5 * 86_400_000, now, &utc_offset_minutes, &long_date);
        assert!(line.contains(", "), "{line}");
    }
}
