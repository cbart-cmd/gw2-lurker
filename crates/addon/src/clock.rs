//! Clock times as the player sees them.
//!
//! The API sends everything in UTC and the addon stores it that way, which is right: two events
//! that happened at the same instant must compare equal whatever the machine's timezone. What was
//! wrong was **drawing** them: the widget showed UTC hours, so a claim at 21:40 in Spain appeared
//! as 19:40 (report of 2026-10-31). Conversion happens here, at the edge, once.
//!
//! Pure formatting, no clock of its own, so the tests can pin an instant.

use std::sync::OnceLock;

use gw2lurker_core::Timestamp;
use jiff::tz::TimeZone;
use jiff::ZonedDateTime;

/// The machine's timezone, resolved once: the field is only read.
fn local_zone() -> &'static TimeZone {
    static ZONE: OnceLock<TimeZone> = OnceLock::new();
    ZONE.get_or_init(TimeZone::system)
}

/// `HH:MM` in the player's local time.
pub fn clock(at: Timestamp) -> String {
    local(at).strftime("%H:%M").to_string()
}

/// `HH:MM:SS` in the player's local time, for the alert lines where seconds matter.
pub fn clock_seconds(at: Timestamp) -> String {
    local(at).strftime("%H:%M:%S").to_string()
}

/// An instant from the API, moved to the machine's timezone.
pub fn local(at: Timestamp) -> ZonedDateTime {
    at.to_zoned_datetime(local_zone().clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw2lurker_core::SignedDuration;

    /// The same instant built from a UTC timestamp, for the tests.
    fn from_utc(seconds: i64, nanos: i32) -> Option<Timestamp> {
        Timestamp::new(seconds, nanos).ok()
    }

    fn utc_clock(at: Timestamp) -> (i8, i8) {
        let utc = at.to_zoned_datetime(TimeZone::UTC);
        (utc.hour(), utc.minute())
    }

    #[test]
    fn rf19_the_clock_uses_the_players_timezone_and_not_utc() {
        // 19:40 UTC. En Madrid (UTC+1/+2) la hora que se enseña no es la de UTC, que era el bug.
        let at = from_utc(1_793_475_600, 0).expect("instante válido");
        let shown = clock(at);
        assert_eq!(shown.len(), 5, "HH:MM");
        assert_eq!(clock_seconds(at).len(), 8, "HH:MM:SS");

        let offset = local_zone().to_offset(at).seconds();
        let shifted = at + SignedDuration::from_secs(i64::from(offset));
        let (hour, minute) = utc_clock(shifted);
        assert_eq!(shown, format!("{hour:02}:{minute:02}"));
    }

    #[test]
    fn rf19_the_same_instant_is_formatted_the_same_way_twice() {
        let at = from_utc(1_793_475_600, 0).expect("instante válido");
        assert_eq!(clock(at), clock(at));
        let offset = local_zone().to_offset(at).seconds();
        let shifted = at + SignedDuration::from_secs(i64::from(offset));
        assert_eq!(local(at).hour(), utc_clock(shifted).0);
    }
}
