//! Timestamps without a date library.

use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A moment as the server writes it: `2026-12-09T10:05:40.278982+00:00`. Kept as text, so nothing gets lost.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(String);

impl Timestamp {
    /// The text as it came.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The same moment as [`SystemTime`], `None` if the text isn't a date we understand.
    pub fn to_system_time(&self) -> Option<SystemTime> {
        let s = &self.0;
        if !s.is_ascii() || s.len() < 20 {
            return None;
        }
        let n = |a: usize, b: usize| -> Option<i64> {
            let d = s.get(a..b)?;
            d.bytes().all(|c| c.is_ascii_digit()).then(|| d.parse().ok())?
        };
        let b = s.as_bytes();
        if b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let (month, day, hour, min, sec) = (n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
        let year = n(0, 4)?;
        if !valid_date(year, month, day) || hour > 23 || min > 59 || sec > 60 {
            return None;
        }
        let mut rest = &s[19..];
        let mut nanos = 0u32;
        if let Some(r) = rest.strip_prefix('.') {
            let len = r.bytes().take_while(u8::is_ascii_digit).count();
            if len == 0 {
                return None;
            }
            nanos = format!("{:0<9}", &r[..len.min(9)]).parse().ok()?;
            rest = &r[len..];
        }
        let offset = match rest {
            "Z" | "z" => 0,
            _ => {
                let sign = match rest.as_bytes().first()? {
                    b'+' => 1,
                    b'-' => -1,
                    _ => return None,
                };
                let (h, m) = rest[1..].split_once(':')?;
                if h.len() != 2 || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
                if h > 23 || m > 59 {
                    return None;
                }
                sign * (h * 3600 + m * 60)
            }
        };
        from_unix(days(year, month, day) * 86400 + hour * 3600 + min * 60 + sec - offset, nanos)
    }
}

impl From<&str> for Timestamp {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl std::fmt::Display for Timestamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn from_unix(secs: i64, nanos: u32) -> Option<SystemTime> {
    let whole = Duration::from_secs(secs.unsigned_abs());
    let t = if secs < 0 { UNIX_EPOCH.checked_sub(whole)? } else { UNIX_EPOCH.checked_add(whole)? };
    t.checked_add(Duration::from_nanos(nanos.into()))
}

fn valid_date(year: i64, month: i64, day: i64) -> bool {
    let last = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return false,
    };
    (1..=last).contains(&day)
}

/// Days since 1970-01-01, proleptic gregorian.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The date in a cookie's `Expires`: `Thu, 01 Jan 1970 00:00:00 GMT`.
pub(crate) fn http_date(s: &str) -> Option<SystemTime> {
    let s = s.trim().replace('-', " ");
    let mut p = s.split_once(',')?.1.split_whitespace();
    let day: i64 = p.next()?.parse().ok()?;
    let month = p.next()?.to_ascii_lowercase();
    let month = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
        .iter()
        .position(|m| month.starts_with(m))? as i64
        + 1;
    let year: i64 = p.next()?.parse().ok()?;
    let mut t = p.next()?.split(':').map(|x| x.parse::<i64>().ok());
    let (h, m, sec) = (t.next()??, t.next()??, t.next()??);
    if !(1600..=9999).contains(&year)
        || !valid_date(year, month, day)
        || !(0..24).contains(&h)
        || !(0..60).contains(&m)
        || !(0..=60).contains(&sec)
    {
        return None;
    }
    from_unix(days(year, month, day) * 86400 + h * 3600 + m * 60 + sec, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix(s: &str) -> Option<u128> {
        Timestamp::from(s).to_system_time().map(|t| t.duration_since(UNIX_EPOCH).unwrap().as_micros())
    }

    #[test]
    fn parses_what_the_site_sends() {
        assert_eq!(unix("1970-01-01T00:00:00+00:00"), Some(0));
        assert_eq!(unix("2026-12-09T10:05:40.278982+00:00"), Some(1_796_810_740_278_982));
        assert_eq!(unix("2026-12-09T12:05:40+02:00"), Some(1_796_810_740_000_000));
        assert_eq!(unix("2026-12-09T10:05:40Z"), Some(1_796_810_740_000_000));
        assert_eq!(unix("2024-02-29T00:00:00Z"), Some(1_709_164_800_000_000));
    }

    #[test]
    fn nonsense_is_none() {
        for s in [
            "",
            "yesterday",
            "1900-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-01T12:00:00+24:00",
            "2026-01-01T12:00:00-01:60",
            "2026-01-01T12:00:00++1:00",
            "2026-13-09T10:05:40Z",
            "2026-12-09T10:05:40",
            "2026-12-09T10:05:40.Z",
            "2026-12-09T10:05:40+0",
            "2026-12-09T10:05:40+é1:00",
            "+026-12-09T10:05:40Z",
        ] {
            assert_eq!(Timestamp::from(s).to_system_time(), None, "{s}");
        }
    }

    #[test]
    fn cookie_dates() {
        assert_eq!(http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(UNIX_EPOCH));
        assert_eq!(
            http_date("Wed, 09-Dec-2026 10:05:40 GMT"),
            UNIX_EPOCH.checked_add(Duration::from_secs(1_796_810_740))
        );
        assert_eq!(http_date("soon"), None);
        assert_eq!(http_date("Sun, 29 Feb 2026 00:00:00 GMT"), None);
        assert!(http_date("Tue, 29 Feb 2000 00:00:00 GMT").is_some());
    }
}
