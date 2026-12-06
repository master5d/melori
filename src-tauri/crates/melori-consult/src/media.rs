//! Dates of imported session recordings.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};

/// Parse ffprobe's `format_tags=creation_time` output into a `YYYY-MM-DD`
/// date in the machine's local time zone — the same rule md-pipeline and the
/// engine use for `.docx`, so one session gets one date whichever way it is
/// imported. A timestamp without a zone is taken as it stands.
pub fn parse_creation_time(stdout: &str) -> Option<String> {
    stdout.lines().find_map(|line| {
        let value = line
            .split_once('=')
            .map_or(line, |(_, value)| value)
            .trim()
            .trim_matches('"');
        creation_date(value, &Local)
    })
}

fn creation_date<Tz: chrono::TimeZone>(value: &str, zone: &Tz) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let date: NaiveDate = if let Ok(stamp) = DateTime::parse_from_rfc3339(value) {
        stamp.with_timezone(zone).date_naive()
    } else {
        NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f")
            .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f"))
            .ok()?
            .date()
    };
    Some(date.format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::{creation_date, parse_creation_time};
    use chrono::{DateTime, FixedOffset, Local};

    #[test]
    fn utc_creation_time_becomes_the_local_date() {
        let value = "2021-03-04T03:30:00.000000Z";
        let expected = DateTime::parse_from_rfc3339(value)
            .unwrap()
            .with_timezone(&Local)
            .date_naive()
            .format("%Y-%m-%d")
            .to_string();
        assert_eq!(
            parse_creation_time(&format!("TAG:creation_time={value}\n")),
            Some(expected)
        );
    }

    #[test]
    fn an_evening_session_west_of_utc_keeps_its_own_day() {
        let chicago = FixedOffset::west_opt(6 * 3600).unwrap();
        assert_eq!(
            creation_date("2021-03-05T01:30:00Z", &chicago),
            Some("2021-03-04".into())
        );
        assert_eq!(
            creation_date("2021-03-04T19:30:00-06:00", &chicago),
            Some("2021-03-04".into())
        );
    }

    #[test]
    fn a_zoneless_timestamp_is_taken_as_it_stands() {
        let chicago = FixedOffset::west_opt(6 * 3600).unwrap();
        assert_eq!(
            creation_date("2021-03-04 23:30:00", &chicago),
            Some("2021-03-04".into())
        );
    }

    #[test]
    fn junk_and_empty_values_give_no_date() {
        assert_eq!(parse_creation_time("creation_time=not-a-date"), None);
        assert_eq!(parse_creation_time(""), None);
        assert_eq!(parse_creation_time("TAG:creation_time=\n"), None);
    }
}
