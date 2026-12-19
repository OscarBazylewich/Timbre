//! The clock: the local time where the app shows or stores it (the log's stamps, History's days, a profile's
//! "added" and "changed", a backup's name), and a fixed clock for tests, so what they store is the same each run.

use chrono::{Datelike, Local, TimeZone, Timelike};

/// A moment: seconds since 1970 (as Python's time.time()) and the local date and time then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub unix: f64,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Moment {
    /// The local date and time of a moment given in seconds since 1970 (on this PC's time zone).
    pub fn local(unix: f64) -> Moment {
        let secs = unix.floor() as i64;
        let nanos = ((unix - unix.floor()) * 1e9) as u32;
        match Local.timestamp_opt(secs, nanos).earliest() {
            Some(t) => Moment {
                unix,
                year: t.year(),
                month: t.month(),
                day: t.day(),
                hour: t.hour(),
                minute: t.minute(),
                second: t.second(),
            },
            None => Moment {
                unix,
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
        }
    }

    /// "YYYY-MM-DD HH:MM:SS" (the log's stamp).
    pub fn stamp(&self) -> String {
        format!(
            "{} {:02}:{:02}:{:02}",
            self.date(),
            self.hour,
            self.minute,
            self.second
        )
    }

    /// "YYYY-MM-DD HH:MM" (a profile's "added" and "changed").
    pub fn minute_stamp(&self) -> String {
        format!("{} {:02}:{:02}", self.date(), self.hour, self.minute)
    }

    /// "YYYY-MM-DD HHMMSS" (a file name: "before restore 2026-12-19 102030.zip").
    pub fn file_stamp(&self) -> String {
        format!(
            "{} {:02}{:02}{:02}",
            self.date(),
            self.hour,
            self.minute,
            self.second
        )
    }

    /// "YYYY-MM-DD".
    pub fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Where the time comes from: the system's clock in the app, a fixed one in tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> Moment;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Moment {
        let now = Local::now();
        Moment {
            unix: now.timestamp() as f64 + f64::from(now.timestamp_subsec_nanos()) / 1e9,
            year: now.year(),
            month: now.month(),
            day: now.day(),
            hour: now.hour(),
            minute: now.minute(),
            second: now.second(),
        }
    }
}

/// A clock that always says the same moment.
pub struct FixedClock(pub Moment);

impl Clock for FixedClock {
    fn now(&self) -> Moment {
        self.0
    }
}
