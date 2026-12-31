//! The clock TypeScript code reads: `Date.now()`, `new Date()`,
//! `performance.now()`, the timers' deadlines and local time.

use std::{
    sync::OnceLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::runtime::Heap;

/// A clock of the host's, in place of the system's: for example one that
/// tests move by hand.
pub trait Clock {
    /// Now, for durations.
    fn now(&self) -> Instant;

    /// Now, in milliseconds since the Unix epoch.
    fn unix_ms(&self) -> f64;

    /// What `performance.now()` gives, when it is not how far [`Clock::now`]
    /// is from when the clock was set.
    fn performance_now(&self) -> Option<f64> {
        None
    }

    /// How far local time is ahead of UTC at `unix_ms`, in milliseconds
    /// (by default in the system's time zone).
    fn local_offset(&self, unix_ms: f64) -> f64 {
        system_offset(unix_ms)
    }

    /// The least a timer waits: a shorter delay is this one. By default 1
    /// ms, as in Node; browsers have none.
    fn least_delay(&self) -> Duration {
        LEAST_DELAY
    }
}

/// See [`Clock::least_delay`].
const LEAST_DELAY: Duration = Duration::from_millis(1);

/// How far the system's local time (of `TZ`, or else its setting) is ahead
/// of UTC at `unix_ms`, in milliseconds.
fn system_offset(unix_ms: f64) -> f64 {
    #[cfg(unix)]
    {
        let secs = (unix_ms / 1000.0).floor() as libc::time_t;
        let mut tm = std::mem::MaybeUninit::<libc::tm>::zeroed();
        // SAFETY: both point to values of these types.
        let tm = unsafe {
            if libc::localtime_r(&secs, tm.as_mut_ptr()).is_null() {
                return 0.0;
            }
            tm.assume_init()
        };
        tm.tm_gmtoff as f64 * 1000.0
    }
    #[cfg(windows)]
    {
        // (The C library knows no time before 1970: the offset then.)
        let secs = (unix_ms / 1000.0).floor().max(86_400.0) as libc::time_t;
        let mut local = std::mem::MaybeUninit::<libc::tm>::zeroed();
        let mut utc = std::mem::MaybeUninit::<libc::tm>::zeroed();
        // SAFETY: all point to values of these types.
        let (local, utc) = unsafe {
            if libc::localtime_s(local.as_mut_ptr(), &secs) != 0
                || libc::gmtime_s(utc.as_mut_ptr(), &secs) != 0
            {
                return 0.0;
            }
            (local.assume_init(), utc.assume_init())
        };
        // The two are at most a day apart.
        let day = match (local.tm_year - utc.tm_year, local.tm_yday - utc.tm_yday) {
            (0, d) => d,
            (y, _) => y,
        };
        let minutes = (day * 24 + local.tm_hour - utc.tm_hour) * 60 + local.tm_min - utc.tm_min;
        f64::from(minutes) * 60_000.0
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = unix_ms;
        0.0
    }
}

/// A host's clock, and when it was set.
pub(crate) struct HostClock {
    clock: Box<dyn Clock>,
    start: Instant,
}

impl Heap {
    /// Has TypeScript code read `clock`; `performance.now()` counts from
    /// now.
    pub fn set_clock(&mut self, clock: Box<dyn Clock>) {
        let start = clock.now();
        self.clock = Some(HostClock { clock, start });
    }

    /// Now on the code's clock.
    pub fn now(&self) -> Instant {
        match &self.clock {
            Some(c) => c.clock.now(),
            None => Instant::now(),
        }
    }

    /// When a timer of `ms` milliseconds started now is due; one too far
    /// for a clock to tell, in some decades.
    pub fn timer_deadline(&self, ms: f64) -> Instant {
        let least = (self.clock.as_ref()).map_or(LEAST_DELAY, |c| c.clock.least_delay());
        // (No delay for what is no number of milliseconds: NaN, and infinity,
        // as in browsers.)
        let ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
        let delay = Duration::try_from_secs_f64(ms / 1000.0).unwrap_or(Duration::MAX);
        let now = self.now();
        now.checked_add(delay.max(least))
            .unwrap_or_else(|| now + Duration::from_secs(60 * 60 * 24 * 365 * 30))
    }

    /// `Date.now()`.
    pub(crate) fn date_now(&self) -> f64 {
        match &self.clock {
            Some(c) => c.clock.unix_ms().floor(),
            None => (SystemTime::now().duration_since(UNIX_EPOCH))
                .map(|d| d.as_millis() as f64)
                .unwrap_or(0.0),
        }
    }

    /// How far local time is ahead of UTC at `unix_ms` (0 for no time).
    pub(crate) fn local_offset(&self, unix_ms: f64) -> f64 {
        if !unix_ms.is_finite() || unix_ms.abs() > 8.65e15 {
            return 0.0;
        }
        match &self.clock {
            Some(c) => c.clock.local_offset(unix_ms),
            None => system_offset(unix_ms),
        }
    }

    /// `performance.now()`.
    pub(crate) fn performance_now(&self) -> f64 {
        static START: OnceLock<Instant> = OnceLock::new();
        if let Some(ms) = self.clock.as_ref().and_then(|c| c.clock.performance_now()) {
            return ms;
        }
        let start = match &self.clock {
            Some(c) => c.start,
            None => *START.get_or_init(Instant::now),
        };
        self.now().saturating_duration_since(start).as_secs_f64() * 1000.0
    }
}
