// pattern: Mixed (pure state machine + small native idle probe)
//! Notices when the user comes back after a long absence. Only the time since
//! the last input is read, never what was typed or clicked.

pub(crate) const AWAY_SECS: i64 = 30 * 60;
/// Closing PawChan for a while is normal; only a long absence counts.
const RESTART_AWAY_SECS: i64 = 6 * 60 * 60;
pub(crate) const BACK_SECS: i64 = 60;

/// Seconds since the last keyboard or mouse input, if the platform tells.
#[cfg(windows)]
pub(crate) fn idle_seconds() -> Option<i64> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        GetLastInputInfo(&mut info)
            .as_bool()
            .then(|| i64::from(GetTickCount().wrapping_sub(info.dwTime) / 1000))
    }
}

/// Elsewhere only a suspended machine is noticed, through the gap in polling.
#[cfg(not(windows))]
pub(crate) fn idle_seconds() -> Option<i64> {
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Absence {
    pub since: i64,
    pub seconds: i64,
}

#[derive(Debug)]
pub(crate) struct PresenceTracker {
    last_poll: Option<i64>,
    last_seen: Option<i64>,
    away_since: Option<i64>,
}

impl PresenceTracker {
    /// `last_seen` is what the previous run saved.
    pub(crate) fn new(last_seen: Option<i64>, now: i64) -> Self {
        Self {
            last_poll: None,
            last_seen,
            away_since: last_seen.filter(|seen| now - seen >= RESTART_AWAY_SECS),
        }
    }

    pub(crate) fn last_seen(&self) -> Option<i64> {
        self.last_seen
    }

    /// Returns the absence once, when it ends.
    pub(crate) fn poll(&mut self, idle: Option<i64>, now: i64) -> Option<Absence> {
        let gap_started = self
            .last_poll
            .replace(now)
            .filter(|last| now - last >= AWAY_SECS);
        if self.away_since.is_none() {
            self.away_since = gap_started;
        }
        let idle = idle.unwrap_or(0).max(0);
        if idle >= AWAY_SECS && self.away_since.is_none() {
            self.away_since = Some(now - idle);
        }
        if idle >= BACK_SECS {
            return None;
        }
        self.last_seen = Some(now);
        self.away_since.take().map(|since| Absence {
            since,
            seconds: now - since,
        })
    }
}

/// What the character is asked to do when the user returns.
pub(crate) fn welcome_instruction(
    absence: Absence,
    finished: u32,
    failed: u32,
    time_of_day: &str,
) -> String {
    let length = match absence.seconds / 3600 {
        0 => "a while",
        1..=4 => "a few hours",
        5..=20 => "many hours",
        _ => "a day or more",
    };
    let mut news = String::new();
    if finished > 0 {
        news.push_str(&format!(
            " Meanwhile the user's coding agents finished {finished} task(s)."
        ));
    }
    if failed > 0 {
        news.push_str(&format!(
            " They also hit {failed} error(s), so the user may want to look."
        ));
    }
    format!(
        "The user has just come back after {length}. {time_of_day}{news} Welcome them back in character \
         with one short, warm message. Mention agent results only if given above, and never invent any. \
         Do not state how long they were away, do not say or imply that you were watching them, \
         do not demand a reply and do not use tools. If a greeting would not fit the conversation \
         or the user asked for space, reply with exactly PASS."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_return_is_reported_once() {
        let mut tracker = PresenceTracker::new(None, 0);
        assert_eq!(tracker.poll(Some(0), 0), None);
        assert_eq!(tracker.poll(Some(600), 600), None);
        assert_eq!(tracker.poll(Some(1900), 1900), None);
        assert_eq!(tracker.poll(Some(3600), 3600), None);
        assert_eq!(
            tracker.poll(Some(2), 3700),
            Some(Absence {
                since: 0,
                seconds: 3700
            })
        );
        assert_eq!(tracker.poll(Some(0), 3715), None);
        // A short pause is not an absence.
        assert_eq!(tracker.poll(Some(900), 4600), None);
        assert_eq!(tracker.poll(Some(1), 4700), None);
    }

    #[test]
    fn sleep_counts_as_away_without_an_idle_probe() {
        let mut tracker = PresenceTracker::new(None, 0);
        assert_eq!(tracker.poll(None, 0), None);
        assert_eq!(tracker.poll(None, 15), None);
        let absence = tracker.poll(None, 15 + 7200).unwrap();
        assert_eq!(absence.seconds, 7200);
        assert_eq!(tracker.last_seen(), Some(7215));
    }

    #[test]
    fn only_a_long_gap_between_runs_counts() {
        assert!(PresenceTracker::new(Some(0), 7200)
            .poll(Some(0), 7210)
            .is_none());
        let absence = PresenceTracker::new(Some(0), 30_000)
            .poll(Some(0), 30_010)
            .unwrap();
        assert_eq!(absence.seconds, 30_010);
        // Started by the system while nobody is there: wait for the user.
        let mut unattended = PresenceTracker::new(Some(0), 30_000);
        assert!(unattended.poll(Some(500), 30_010).is_none());
        assert!(unattended.poll(Some(1), 30_100).is_some());
    }

    #[test]
    fn instructions_mention_only_real_results() {
        let absence = Absence {
            since: 0,
            seconds: 7200,
        };
        let quiet = welcome_instruction(absence, 0, 0, "It is evening.");
        assert!(!quiet.contains("finished") && quiet.contains("PASS"));
        let busy = welcome_instruction(absence, 2, 1, "It is evening.");
        assert!(busy.contains("finished 2 task(s)") && busy.contains("1 error(s)"));
    }
}
