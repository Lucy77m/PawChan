// pattern: Functional Core
//! What the notebook counts each day. Only counts and times are kept, never
//! prompts, commands or file names.
use crate::harness::protocol::{HarnessEvent, HarnessState};
use crate::markdown_memory::document::HomeLanguage;
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// A longer silence is a break, not work.
const WORK_GAP_SECS: i64 = 300;
/// Hooks can report the same failure twice in a row.
const DUPLICATE_ERROR_SECS: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct DayRecord {
    /// Finished tasks per harness.
    pub tasks: BTreeMap<String, u32>,
    pub errors: u32,
    pub work_seconds: u32,
    pub touches: u32,
}

pub(crate) type Journal = BTreeMap<NaiveDate, DayRecord>;

/// Turns harness events into daily counts.
#[derive(Debug, Default)]
pub(crate) struct WorkClock {
    last_event: Option<i64>,
    last_error: HashMap<String, i64>,
}

impl WorkClock {
    pub(crate) fn record(
        &mut self,
        journal: &mut Journal,
        event: &HarnessEvent,
        now: DateTime<Local>,
    ) -> bool {
        let seconds = now.timestamp();
        let day = now.date_naive();
        let mut changed = false;
        if event.state != HarnessState::Idle {
            let gap = self.last_event.replace(seconds).map(|last| seconds - last);
            if let Some(gap) = gap.filter(|gap| (1..=WORK_GAP_SECS).contains(gap)) {
                journal.entry(day).or_default().work_seconds += gap as u32;
                changed = true;
            }
        }
        match event.state {
            HarnessState::Done => {
                *journal
                    .entry(day)
                    .or_default()
                    .tasks
                    .entry(event.harness.as_str().to_string())
                    .or_default() += 1;
                changed = true;
            }
            HarnessState::Error => {
                self.last_error
                    .retain(|_, at| seconds - *at <= DUPLICATE_ERROR_SECS);
                let last = self.last_error.insert(event.session_id.clone(), seconds);
                if last.is_none() {
                    journal.entry(day).or_default().errors += 1;
                    changed = true;
                }
            }
            _ => {}
        }
        changed
    }
}

/// One day as the notebook shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct NotebookDay {
    pub date: String,
    pub chats: u32,
    pub tasks: BTreeMap<String, u32>,
    pub errors: u32,
    pub work_minutes: u32,
    pub touches: u32,
}

impl NotebookDay {
    pub(crate) fn new(date: NaiveDate, chats: u32, record: Option<&DayRecord>) -> Self {
        let record = record.cloned().unwrap_or_default();
        Self {
            date: date.to_string(),
            chats,
            errors: record.errors,
            work_minutes: record.work_seconds / 60,
            touches: record.touches,
            tasks: record.tasks,
        }
    }

    pub(crate) fn task_count(&self) -> u32 {
        self.tasks.values().sum()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.chats == 0 && self.task_count() == 0 && self.touches == 0 && self.work_minutes == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct NotebookMilestone {
    /// "first_day", "chats", "tasks", "days" or "touches".
    pub kind: String,
    pub count: u32,
    pub date: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct NotebookTotals {
    pub days: u32,
    pub chats: u32,
    pub tasks: u32,
    pub errors: u32,
    pub work_minutes: u32,
    pub touches: u32,
    pub busiest_day: Option<NotebookDay>,
    pub favorite_harness: Option<String>,
    pub milestones: Vec<NotebookMilestone>,
}

const CHAT_STEPS: &[u32] = &[10, 100, 500, 1000, 5000, 10000];
const TASK_STEPS: &[u32] = &[1, 10, 50, 100, 500, 1000];
const DAY_STEPS: &[u32] = &[7, 30, 100, 365, 1000];
const TOUCH_STEPS: &[u32] = &[10, 100, 1000];

/// `days` must be in date order.
pub(crate) fn summarize(days: &[NotebookDay]) -> NotebookTotals {
    let mut totals = NotebookTotals::default();
    let mut harnesses: BTreeMap<&str, u32> = BTreeMap::new();
    for day in days.iter().filter(|day| !day.is_empty()) {
        if totals.days == 0 {
            totals.milestones.push(NotebookMilestone {
                kind: "first_day".into(),
                count: 1,
                date: day.date.clone(),
            });
        }
        let tasks = day.task_count();
        for (kind, total, amount, steps) in [
            ("days", &mut totals.days, 1, DAY_STEPS),
            ("chats", &mut totals.chats, day.chats, CHAT_STEPS),
            ("tasks", &mut totals.tasks, tasks, TASK_STEPS),
            ("touches", &mut totals.touches, day.touches, TOUCH_STEPS),
        ] {
            let before = *total;
            *total = total.saturating_add(amount);
            for step in steps
                .iter()
                .filter(|step| before < **step && **step <= *total)
            {
                totals.milestones.push(NotebookMilestone {
                    kind: kind.into(),
                    count: *step,
                    date: day.date.clone(),
                });
            }
        }
        totals.errors = totals.errors.saturating_add(day.errors);
        totals.work_minutes = totals.work_minutes.saturating_add(day.work_minutes);
        for (harness, count) in &day.tasks {
            *harnesses.entry(harness).or_default() += count;
        }
        // Hours at work first, then finished tasks, then conversation.
        let weight = |day: &NotebookDay| (day.work_minutes, day.task_count(), day.chats);
        if totals
            .busiest_day
            .as_ref()
            .is_none_or(|best| weight(day) > weight(best))
        {
            totals.busiest_day = Some(day.clone());
        }
    }
    totals.favorite_harness = harnesses
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(harness, _)| harness.to_string());
    totals
}

pub(crate) fn harness_label(id: &str) -> &str {
    match id {
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        "antigravity" => "Antigravity",
        "dsh" | "deepseek-harness" => "DeepSeek Harness",
        other => other,
    }
}

/// The part of a day page that PawChan writes.
pub(crate) fn render_day(day: &NotebookDay, language: HomeLanguage) -> String {
    let mut lines = Vec::new();
    let zh = language == HomeLanguage::Zh;
    if day.chats > 0 {
        lines.push(if zh {
            format!("- 聊了 {} 句", day.chats)
        } else {
            format!("- Messages you sent: {}", day.chats)
        });
    }
    for (harness, count) in &day.tasks {
        let harness = harness_label(harness);
        lines.push(if zh {
            format!("- {harness} 完成了 {count} 个任务")
        } else {
            format!("- Tasks {harness} finished: {count}")
        });
    }
    if day.work_minutes > 0 {
        lines.push(if zh {
            format!("- 一起工作了 {} 分钟", day.work_minutes)
        } else {
            format!("- Minutes at work together: {}", day.work_minutes)
        });
    }
    if day.errors > 0 {
        lines.push(if zh {
            format!("- 遇到 {} 次报错", day.errors)
        } else {
            format!("- Errors along the way: {}", day.errors)
        });
    }
    if day.touches > 0 {
        lines.push(if zh {
            format!("- 摸摸戳戳 {} 次", day.touches)
        } else {
            format!("- Pats and pokes: {}", day.touches)
        });
    }
    if lines.is_empty() {
        lines.push(if zh {
            "- 安静的一天".into()
        } else {
            "- A quiet day".into()
        });
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::protocol::HarnessKind;
    use chrono::TimeZone;

    fn event(state: HarnessState) -> HarnessEvent {
        HarnessEvent {
            harness: HarnessKind::ClaudeCode,
            session_id: "s".into(),
            model_name: None,
            state,
            summary: "secret prompt".into(),
            active_subagents: 0,
            timestamp: String::new(),
        }
    }

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn events_become_counts_without_any_text() {
        let mut clock = WorkClock::default();
        let mut journal = Journal::new();
        assert!(!clock.record(&mut journal, &event(HarnessState::Thinking), at(1, 10, 0)));
        assert!(clock.record(&mut journal, &event(HarnessState::Error), at(1, 10, 2)));
        // The same failure reported twice counts once.
        clock.record(&mut journal, &event(HarnessState::Error), at(1, 10, 2));
        clock.record(&mut journal, &event(HarnessState::Done), at(1, 10, 4));
        // A long break is not work.
        clock.record(&mut journal, &event(HarnessState::Done), at(1, 12, 0));
        let record = &journal[&at(1, 0, 0).date_naive()];
        assert_eq!(record.work_seconds, 240);
        assert_eq!(record.errors, 1);
        assert_eq!(record.tasks["claude-code"], 2);
        assert!(!serde_json::to_string(&journal).unwrap().contains("secret"));
    }

    fn day(date: u32, chats: u32, tasks: u32, minutes: u32) -> NotebookDay {
        NotebookDay {
            date: format!("2026-12-{date:02}"),
            chats,
            tasks: (tasks > 0)
                .then(|| ("codex".to_string(), tasks))
                .into_iter()
                .collect(),
            errors: 1,
            work_minutes: minutes,
            touches: 0,
        }
    }

    #[test]
    fn totals_find_the_busiest_day_and_milestones() {
        let days = [
            day(1, 4, 0, 0),
            day(2, 0, 0, 0),
            day(3, 8, 12, 90),
            day(4, 99, 0, 5),
        ];
        let totals = summarize(&days);
        assert_eq!((totals.days, totals.chats, totals.tasks), (3, 111, 12));
        assert_eq!(totals.busiest_day.unwrap().date, "2026-12-03");
        assert_eq!(totals.favorite_harness.as_deref(), Some("codex"));
        let reached: Vec<_> = totals
            .milestones
            .iter()
            .map(|step| (step.kind.as_str(), step.count, step.date.as_str()))
            .collect();
        assert_eq!(
            reached,
            [
                ("first_day", 1, "2026-12-01"),
                ("chats", 10, "2026-12-03"),
                ("tasks", 1, "2026-12-03"),
                ("tasks", 10, "2026-12-03"),
                ("chats", 100, "2026-12-04"),
            ]
        );
        assert_eq!(summarize(&[]), NotebookTotals::default());
    }

    #[test]
    fn day_pages_are_readable() {
        let text = render_day(&day(3, 8, 12, 90), HomeLanguage::Zh);
        assert!(text.contains("聊了 8 句") && text.contains("Codex 完成了 12 个任务"));
        assert!(render_day(&day(2, 0, 0, 0), HomeLanguage::En).contains("Errors"));
    }
}
