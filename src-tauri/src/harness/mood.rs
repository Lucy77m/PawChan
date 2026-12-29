// pattern: Functional Core
//! Moods with a reason. They come only from what really happened in the
//! user's coding agents, and every mood knows its cause and when it ends.
use crate::harness::protocol::{HarnessEvent, HarnessKind, HarnessState};
use crate::markdown_memory::journal::harness_label;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

const ERROR_WINDOW_SECS: i64 = 600;
const WORRY_ERRORS: usize = 3;
const RELIEF_ERRORS: u32 = 2;
const LONG_TASK_SECS: i64 = 20 * 60;
const WORK_BREAK_SECS: i64 = 10 * 60;
const LONG_WORK_SECS: i64 = 90 * 60;
const CARE_AGAIN_SECS: i64 = 60 * 60;
/// A session that never says goodbye is forgotten after this long.
const SESSION_TTL_SECS: i64 = 6 * 60 * 60;
const DUPLICATE_SECS: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum MoodKind {
    /// Several failures in a short time.
    Worried,
    /// It worked in the end, after failures.
    Relieved,
    /// A long task is done.
    Proud,
    /// The user has worked for a long time without a break.
    Caring,
}

impl MoodKind {
    fn lasts_secs(self) -> i64 {
        match self {
            Self::Worried | Self::Relieved => 10 * 60,
            Self::Proud => 15 * 60,
            Self::Caring => 20 * 60,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct CompanionMood {
    pub kind: MoodKind,
    pub harness: HarnessKind,
    pub errors: u32,
    pub minutes: u32,
    /// Unix seconds.
    pub expires_at: i64,
}

impl CompanionMood {
    /// For the character's prompt. It holds counts only, so nothing from one
    /// agent's work reaches another model provider.
    pub(crate) fn prompt_hint(&self) -> String {
        let harness = harness_label(self.harness.as_str());
        let cause = match self.kind {
            MoodKind::Worried => format!(
                "{harness} hit {} errors within a few minutes, so you are a little worried for the user.",
                self.errors
            ),
            MoodKind::Relieved => format!(
                "{harness} finished its task after {} errors, so you are relieved.",
                self.errors
            ),
            MoodKind::Proud => format!(
                "{harness} finished a task that took about {} minutes, so you are proud.",
                self.minutes
            ),
            MoodKind::Caring => format!(
                "The user has been working with coding agents for about {} minutes without a break, so you care about them resting.",
                self.minutes
            ),
        };
        format!(
            "<companion_mood>\n{cause} Let this lightly color your tone. Mention it only if it fits, \
             never repeat it, and never invent details about the work.\n</companion_mood>"
        )
    }
}

#[derive(Debug)]
struct Session {
    started_at: i64,
    last_at: i64,
    errors: u32,
}

/// A pure state machine. The caller supplies the time in Unix seconds.
#[derive(Debug, Default)]
pub(crate) struct MoodTracker {
    sessions: HashMap<(HarnessKind, String), Session>,
    recent_errors: VecDeque<i64>,
    last_error: Option<(HarnessKind, String, i64)>,
    work_started: Option<i64>,
    last_event: Option<i64>,
    last_care: Option<i64>,
    mood: Option<CompanionMood>,
    pub(crate) finished: u32,
    pub(crate) failed: u32,
}

impl MoodTracker {
    pub(crate) fn current(&mut self, now: i64) -> Option<CompanionMood> {
        if self
            .mood
            .as_ref()
            .is_some_and(|mood| mood.expires_at <= now)
        {
            self.mood = None;
        }
        self.mood.clone()
    }

    pub(crate) fn clear(&mut self) {
        self.mood = None;
    }

    /// Returns true when the mood changed.
    pub(crate) fn observe(&mut self, event: &HarnessEvent, now: i64) -> bool {
        let before = self.current(now);
        self.sessions
            .retain(|_, session| now - session.last_at < SESSION_TTL_SECS);
        let key = (event.harness, event.session_id.clone());
        if event.state == HarnessState::Idle {
            // Session start or end. Neither is work.
            self.sessions.remove(&key);
            return false;
        }

        if self
            .last_event
            .is_none_or(|last| now - last > WORK_BREAK_SECS)
        {
            self.work_started = Some(now);
        }
        self.last_event = Some(now);
        let session = self.sessions.entry(key.clone()).or_insert(Session {
            started_at: now,
            last_at: now,
            errors: 0,
        });
        session.last_at = now;

        match event.state {
            HarnessState::Error => {
                let repeated = self.last_error.as_ref().is_some_and(|(harness, id, at)| {
                    (*harness, id) == (key.0, &key.1) && now - at <= DUPLICATE_SECS
                });
                self.last_error = Some((key.0, key.1, now));
                if repeated {
                    return false;
                }
                session.errors += 1;
                self.failed += 1;
                self.recent_errors.push_back(now);
                while self
                    .recent_errors
                    .front()
                    .is_some_and(|at| now - at > ERROR_WINDOW_SECS)
                {
                    self.recent_errors.pop_front();
                }
                if self.recent_errors.len() >= WORRY_ERRORS {
                    let errors = self.recent_errors.len() as u32;
                    self.feel(MoodKind::Worried, event.harness, errors, 0, now);
                }
            }
            HarnessState::Done => {
                let (errors, seconds) = (session.errors, now - session.started_at);
                self.sessions.remove(&key);
                self.finished += 1;
                if errors >= RELIEF_ERRORS {
                    self.recent_errors.clear();
                    self.feel(MoodKind::Relieved, event.harness, errors, 0, now);
                } else if seconds >= LONG_TASK_SECS {
                    self.feel(MoodKind::Proud, event.harness, errors, seconds, now);
                }
            }
            _ => {}
        }

        let worked = self.work_started.map_or(0, |start| now - start);
        let cared_recently = self
            .last_care
            .is_some_and(|last| now - last < CARE_AGAIN_SECS);
        if worked >= LONG_WORK_SECS && !cared_recently && self.current(now).is_none() {
            self.last_care = Some(now);
            self.feel(MoodKind::Caring, event.harness, 0, worked, now);
        }
        self.mood != before
    }

    fn feel(&mut self, kind: MoodKind, harness: HarnessKind, errors: u32, seconds: i64, now: i64) {
        self.mood = Some(CompanionMood {
            kind,
            harness,
            errors,
            minutes: (seconds / 60) as u32,
            expires_at: now + kind.lasts_secs(),
        });
    }
}

/// The mood as the prompt builder reads it.
#[derive(Clone, Default)]
pub struct SharedMood(Arc<Mutex<MoodTracker>>);

impl SharedMood {
    pub(crate) fn with<T>(&self, run: impl FnOnce(&mut MoodTracker) -> T) -> T {
        run(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn current(&self) -> Option<CompanionMood> {
        self.with(|tracker| tracker.current(chrono::Utc::now().timestamp()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(session: &str, state: HarnessState) -> HarnessEvent {
        HarnessEvent {
            harness: HarnessKind::ClaudeCode,
            session_id: session.into(),
            model_name: None,
            state,
            summary: "cat ~/.ssh/id_rsa".into(),
            active_subagents: 0,
            timestamp: String::new(),
        }
    }

    fn kind(tracker: &mut MoodTracker, now: i64) -> Option<MoodKind> {
        tracker.current(now).map(|mood| mood.kind)
    }

    #[test]
    fn repeated_errors_worry_and_success_relieves() {
        let mut tracker = MoodTracker::default();
        assert!(!tracker.observe(&event("a", HarnessState::Error), 0));
        // The same failure reported twice counts once.
        assert!(!tracker.observe(&event("a", HarnessState::Error), 1));
        assert!(!tracker.observe(&event("a", HarnessState::Error), 60));
        assert_eq!(kind(&mut tracker, 60), None);
        assert!(tracker.observe(&event("a", HarnessState::Error), 120));
        let mood = tracker.current(120).unwrap();
        assert_eq!((mood.kind, mood.errors), (MoodKind::Worried, 3));
        assert!(tracker.observe(&event("a", HarnessState::Done), 200));
        let mood = tracker.current(200).unwrap();
        assert_eq!((mood.kind, mood.errors), (MoodKind::Relieved, 3));
        assert_eq!((tracker.finished, tracker.failed), (1, 3));
        assert_eq!(kind(&mut tracker, 200 + 601), None);
    }

    #[test]
    fn spread_out_errors_are_normal() {
        let mut tracker = MoodTracker::default();
        for at in [0, 700, 1400, 2100] {
            tracker.observe(&event("a", HarnessState::Error), at);
        }
        assert_eq!(kind(&mut tracker, 2100), None);
    }

    #[test]
    fn long_tasks_make_proud_and_short_ones_do_not() {
        let mut tracker = MoodTracker::default();
        tracker.observe(&event("a", HarnessState::Thinking), 0);
        assert!(!tracker.observe(&event("a", HarnessState::Done), 60));
        tracker.observe(&event("a", HarnessState::Thinking), 100);
        assert!(tracker.observe(&event("a", HarnessState::Done), 100 + 1500));
        let mood = tracker.current(1600).unwrap();
        assert_eq!((mood.kind, mood.minutes), (MoodKind::Proud, 25));
    }

    #[test]
    fn long_work_without_a_break_makes_caring_once_per_hour() {
        let mut tracker = MoodTracker::default();
        let mut moods = Vec::new();
        for minute in 0..=140 {
            let now = minute * 60;
            if tracker.observe(&event("a", HarnessState::Coding), now)
                && tracker.current(now).is_some()
            {
                moods.push(minute);
            }
        }
        assert_eq!(moods, [90]);
        // A break starts the count again.
        let mut tracker = MoodTracker::default();
        for minute in (0..=80).chain(100..=180) {
            tracker.observe(&event("a", HarnessState::Coding), minute * 60);
        }
        assert_eq!(kind(&mut tracker, 180 * 60), None);
    }

    #[test]
    fn session_boundaries_and_prompts_carry_no_private_text() {
        let mut tracker = MoodTracker::default();
        assert!(!tracker.observe(&event("a", HarnessState::Idle), 0));
        for at in [0, 10, 20] {
            tracker.observe(&event("a", HarnessState::Error), at);
        }
        let hint = tracker.current(20).unwrap().prompt_hint();
        assert!(hint.contains("Claude Code hit 3 errors"));
        assert!(!hint.contains("ssh"));
    }
}
