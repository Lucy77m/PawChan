// pattern: Functional Core
//! Multi-session harness state aggregation with idle timeout fallback.
use crate::harness::protocol::{HarnessEvent, HarnessKind, HarnessState, HarnessStateSnapshot};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(crate) const ACTIVE_TTL: Duration = Duration::from_secs(180);
pub(crate) const TERMINAL_TTL: Duration = Duration::from_secs(10);
pub(crate) const WAITING_APPROVAL_TTL: Duration = Duration::from_secs(610);

#[derive(Debug, Clone)]
struct SessionRecord {
    event: HarnessEvent,
    received_at: Instant,
    sequence: u64,
}

#[derive(Default)]
pub struct HarnessStateStore {
    sessions: HashMap<(HarnessKind, String), SessionRecord>,
    next_sequence: u64,
}

impl HarnessStateStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, event: HarnessEvent, now: Instant) -> HarnessStateSnapshot {
        self.next_sequence = self.next_sequence.wrapping_add(1);
        let key = (event.harness, event.session_id.clone());
        if event.state == HarnessState::Idle {
            self.sessions.remove(&key);
        } else {
            self.sessions.insert(
                key,
                SessionRecord {
                    event,
                    received_at: now,
                    sequence: self.next_sequence,
                },
            );
        }
        self.snapshot(now)
    }

    pub fn snapshot(&mut self, now: Instant) -> HarnessStateSnapshot {
        self.sessions.retain(|_, record| {
            let ttl = match record.event.state {
                HarnessState::WaitingApproval => WAITING_APPROVAL_TTL,
                HarnessState::Done | HarnessState::Error => TERMINAL_TTL,
                _ => ACTIVE_TTL,
            };
            now.saturating_duration_since(record.received_at) < ttl
        });

        let selected = self
            .sessions
            .values()
            .max_by_key(|record| (record.event.state.priority(), record.sequence));
        match selected {
            Some(record) => HarnessStateSnapshot {
                harness: Some(record.event.harness),
                session_id: Some(record.event.session_id.clone()),
                model_name: record.event.model_name.clone(),
                state: record.event.state,
                summary: record.event.summary.clone(),
                active_subagents: record.event.active_subagents,
                timestamp: record.event.timestamp.clone(),
                active_sessions: self.sessions.len() as u32,
            },
            None => HarnessStateSnapshot::idle(),
        }
    }

    pub fn active_session_count(&self) -> usize {
        self.sessions.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(harness: HarnessKind, session: &str, state: HarnessState, summary: &str) -> HarnessEvent {
        HarnessEvent {
            harness,
            session_id: session.into(),
            model_name: None,
            state,
            summary: summary.into(),
            active_subagents: 0,
            timestamp: "2026-12-29T09:00:00Z".into(),
        }
    }

    #[test]
    fn latest_events_aggregate_by_priority() {
        let mut store = HarnessStateStore::new();
        let now = Instant::now();
        let snapshot = store.record(
            event(HarnessKind::ClaudeCode, "a", HarnessState::Thinking, "prompt"),
            now,
        );
        assert_eq!(snapshot.state, HarnessState::Thinking);
        assert_eq!(snapshot.harness, Some(HarnessKind::ClaudeCode));
        assert_eq!(snapshot.active_sessions, 1);

        let snapshot = store.record(
            event(HarnessKind::Codex, "b", HarnessState::RunningTool, "cargo test"),
            now,
        );
        assert_eq!(snapshot.state, HarnessState::RunningTool);
        assert_eq!(snapshot.harness, Some(HarnessKind::Codex));
        assert_eq!(snapshot.active_sessions, 2);

        let snapshot = store.record(
            event(HarnessKind::ClaudeCode, "a", HarnessState::Done, "Task completed"),
            now,
        );
        assert_eq!(snapshot.state, HarnessState::RunningTool);
        assert_eq!(snapshot.active_sessions, 2);

        let snapshot = store.record(
            event(HarnessKind::Codex, "b", HarnessState::Idle, "Session ended"),
            now,
        );
        assert_eq!(snapshot.state, HarnessState::Done);
        assert_eq!(snapshot.harness, Some(HarnessKind::ClaudeCode));
        assert_eq!(snapshot.active_sessions, 1);
    }

    #[test]
    fn idle_events_clear_the_session() {
        let mut store = HarnessStateStore::new();
        let now = Instant::now();
        store.record(event(HarnessKind::ClaudeCode, "a", HarnessState::Coding, "Edit"), now);
        let snapshot = store.record(event(HarnessKind::ClaudeCode, "a", HarnessState::Idle, "end"), now);
        assert_eq!(snapshot.state, HarnessState::Idle);
        assert_eq!(snapshot.harness, None);
        assert_eq!(snapshot.active_sessions, 0);
    }

    #[test]
    fn stale_sessions_fall_back_to_idle() {
        let mut store = HarnessStateStore::new();
        let start = Instant::now();
        store.record(event(HarnessKind::ClaudeCode, "a", HarnessState::Coding, "Edit"), start);
        let still_active = store.snapshot(start + Duration::from_secs(30));
        assert_eq!(still_active.state, HarnessState::Coding);

        let expired = store.snapshot(start + ACTIVE_TTL + Duration::from_secs(1));
        assert_eq!(expired.state, HarnessState::Idle);
        assert_eq!(expired.harness, None);
        assert_eq!(store.active_session_count(), 0);
    }

    #[test]
    fn terminal_states_expire_faster_than_active_work() {
        let mut store = HarnessStateStore::new();
        let start = Instant::now();
        store.record(event(HarnessKind::ClaudeCode, "a", HarnessState::Done, "done"), start);
        let visible = store.snapshot(start + Duration::from_secs(5));
        assert_eq!(visible.state, HarnessState::Done);
        let expired = store.snapshot(start + TERMINAL_TTL + Duration::from_millis(1));
        assert_eq!(expired.state, HarnessState::Idle);
    }

    #[test]
    fn waiting_approval_outranks_other_active_states() {
        let mut store = HarnessStateStore::new();
        let now = Instant::now();
        store.record(event(HarnessKind::Codex, "b", HarnessState::RunningTool, "tool"), now);
        let snapshot = store.record(
            event(HarnessKind::ClaudeCode, "a", HarnessState::WaitingApproval, "Bash"),
            now,
        );
        assert_eq!(snapshot.state, HarnessState::WaitingApproval);
        assert_eq!(snapshot.harness, Some(HarnessKind::ClaudeCode));
    }
}
