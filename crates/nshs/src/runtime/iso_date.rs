//! The dates `Date.parse` is given most.

/// The time of `YYYY-MM-DD`, alone (in UTC) or with `THH:mm`, perhaps
/// seconds and up to six digits of them, and a zone (`Z` or `±HH:mm`).
/// `None` for anything else, which the prelude reads (`__parseDate`): other
/// formats, local times and what is no date.
pub fn parse(text: &[u8]) -> Option<f64> {
    let digits = |at: usize, n: usize| {
        let mut value = 0i64;
        for &c in text.get(at..at + n)? {
            value = value * 10 + i64::from(c.is_ascii_digit().then(|| c - b'0')?);
        }
        Some(value)
    };
    let is = |at: usize, c: u8| text.get(at) == Some(&c);
    let (year, month, day) = (digits(0, 4)?, digits(5, 2)?, digits(8, 2)?);
    let date = is(4, b'-') && is(7, b'-') && (1..=12).contains(&month) && (1..=31).contains(&day);
    if !date {
        return None;
    }
    let midnight = days(year, month, day) * 86_400_000;
    if text.len() == 10 {
        return Some(midnight as f64);
    }
    let (hour, minute) = (digits(11, 2)?, digits(14, 2)?);
    if !is(10, b'T') || !is(13, b':') || hour > 23 || minute > 59 {
        return None;
    }
    let (mut at, mut ms) = (16, 0);
    if is(at, b':') {
        let second = digits(17, 2).filter(|&s| s < 60)?;
        ms = second * 1000;
        at = 19;
        if is(at, b'.') {
            let n = text[20..].iter().take_while(|c| c.is_ascii_digit()).count();
            if !(1..=6).contains(&n) {
                return None;
            }
            ms += digits(20, n)? * 1000 / 10i64.pow(n as u32);
            at = 20 + n;
        }
    }
    let offset = match text.get(at)? {
        b'Z' if text.len() == at + 1 => 0,
        sign @ (b'+' | b'-') if text.len() == at + 6 && is(at + 3, b':') => {
            let minutes = digits(at + 1, 2)? * 60 + digits(at + 4, 2)?;
            if *sign == b'-' {
                -minutes
            } else {
                minutes
            }
        }
        _ => return None,
    };
    Some((midnight + (hour * 60 + minute - offset) * 60_000 + ms) as f64)
}

/// The days from 1970-01-01 to a date (after Howard Hinnant's
/// `days_from_civil`).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}
