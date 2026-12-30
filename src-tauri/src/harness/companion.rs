// pattern: Imperative Shell
//! One background loop for everything the companion takes from the user's day:
//! mood, notebook counts, the Markdown mirror and the greeting on return.
use crate::ai::context::AIOrchestrator;
use crate::chat::application::ChatService;
use crate::harness::events::CompanionMoodUpdated;
use crate::harness::mood::SharedMood;
use crate::harness::presence::{idle_seconds, welcome_instruction, Absence, PresenceTracker};
use crate::harness::protocol::HarnessEvent;
use crate::ipc::events::ProactiveTrigger;
use crate::ipc::wire::emit;
use crate::lifecycle::TaskScope;
use crate::markdown_memory::CompanionHome;
use chrono::{DateTime, Local, Utc};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

const TICK: Duration = Duration::from_secs(10);
/// A greeting right at startup would finish before the pet window can show it.
const STARTUP_QUIET: Duration = Duration::from_secs(20);
/// Mirror and save once per this many ticks.
const SAVE_EVERY: u32 = 6;
/// A greeting that cannot be spoken soon is no longer a greeting.
const GREETING_PATIENCE_SECS: i64 = 180;
const LAST_SEEN_FILE: &str = "companion_last_seen.json";

#[derive(Clone)]
pub struct CompanionRuntime {
    app: AppHandle,
    home: CompanionHome,
    mood: SharedMood,
    events: mpsc::UnboundedSender<(HarnessEvent, DateTime<Local>)>,
}

/// A return that still waits for a free moment to be greeted.
struct PendingGreeting {
    absence: Absence,
    noticed_at: i64,
    finished: u32,
    failed: u32,
}

impl CompanionRuntime {
    pub(crate) fn start(
        app: AppHandle,
        app_data: PathBuf,
        home: CompanionHome,
        mood: SharedMood,
        scope: &TaskScope,
    ) -> Self {
        let (events, receiver) = mpsc::unbounded_channel();
        let runtime = Self {
            app,
            home,
            mood,
            events,
        };
        let worker = runtime.clone();
        let stop = scope.token();
        if let Err(error) = scope.spawn_durable("companion-life", async move {
            tokio::select! {
                biased;
                _ = stop.cancelled() => {}
                _ = worker.run(receiver, app_data) => {}
            }
            worker.home.flush().await;
        }) {
            tracing::warn!(target: "companion", %error, "companion loop did not start");
        }
        runtime
    }

    /// Called for every harness event. It must never block the bridge.
    pub(crate) fn observe(&self, event: &HarnessEvent) {
        let _ = self.events.send((event.clone(), Local::now()));
    }

    /// Tell every window about the current mood.
    pub(crate) fn publish_mood(&self) {
        if !self.home.config().mood_enabled {
            self.mood.with(|tracker| tracker.clear());
        }
        let mood = self.mood.current();
        if let Err(error) = emit(&self.app, CompanionMoodUpdated(mood)) {
            tracing::debug!(target: "companion", %error, "failed to emit the mood");
        }
    }

    async fn run(
        &self,
        mut events: mpsc::UnboundedReceiver<(HarnessEvent, DateTime<Local>)>,
        app_data: PathBuf,
    ) {
        let last_seen_path = app_data.join(LAST_SEEN_FILE);
        let mut presence =
            PresenceTracker::new(read_last_seen(&last_seen_path), Utc::now().timestamp());
        let mut saved_seen = presence.last_seen();
        let mut greeting: Option<PendingGreeting> = None;
        let mut counted = (0, 0);
        let mut had_mood = false;
        let mut ticks = 0_u32;
        let mut timer = tokio::time::interval_at(tokio::time::Instant::now() + STARTUP_QUIET, TICK);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                Some((event, at)) = events.recv() => {
                    if self.home.config().journal_enabled {
                        self.on_workshop(|workshop| workshop.observe_harness(&event, at));
                    }
                    if let Some(ai) = self.app.try_state::<AIOrchestrator>() {
                        let character = ai.get_character_id().await;
                        self.home.record_event(&character, &event, at);
                    }
                    let changed = self.mood.with(|tracker| tracker.observe(&event, at.timestamp()));
                    if !self.home.config().mood_enabled {
                        self.mood.with(|tracker| tracker.clear());
                    } else if changed {
                        had_mood = true;
                        self.publish_mood();
                    }
                    continue;
                }
                _ = timer.tick() => {}
            }

            let now = Utc::now().timestamp();
            if had_mood && self.mood.current().is_none() {
                had_mood = false;
                self.publish_mood();
            }

            let totals = self.mood.with(|tracker| (tracker.finished, tracker.failed));
            let idle = idle_seconds();
            if self.home.config().journal_enabled {
                self.on_workshop(|workshop| workshop.tick(idle, Local::now()));
            }
            if let Some(absence) = presence.poll(idle, now) {
                greeting = Some(PendingGreeting {
                    absence,
                    noticed_at: now,
                    finished: totals.0 - counted.0,
                    failed: totals.1 - counted.1,
                });
            }
            if idle.unwrap_or(0) < crate::harness::presence::BACK_SECS {
                counted = totals;
            }
            if let Some(waiting) = &greeting {
                let expired = now - waiting.noticed_at > GREETING_PATIENCE_SECS;
                if expired || self.greet(waiting).await {
                    greeting = None;
                }
            }

            ticks += 1;
            if ticks < SAVE_EVERY {
                continue;
            }
            ticks = 0;
            if presence.last_seen() != saved_seen {
                saved_seen = presence.last_seen();
                write_last_seen(&last_seen_path, saved_seen);
            }
            self.home.flush().await;
            if let Some(ai) = self.app.try_state::<AIOrchestrator>() {
                let character = ai.get_character_id().await;
                if let Err(error) = self.home.sync(&ai.db, &character).await {
                    tracing::warn!(target: "companion", %error, "the Markdown mirror was not updated");
                }
            }
        }
    }

    /// Runs a bookshelf step and tells the windows when the shelf changed.
    fn on_workshop(&self, step: impl FnOnce(&crate::workshop::Workshop) -> bool) {
        let Some(workshop) = self.app.try_state::<crate::workshop::Workshop>() else {
            return;
        };
        if step(&workshop) {
            let _ = emit(&self.app, crate::ipc::events::WorkshopUpdated);
        }
    }

    /// Returns true when the greeting is settled: spoken, or not wanted.
    async fn greet(&self, waiting: &PendingGreeting) -> bool {
        let (Some(ai), Some(chat)) = (
            self.app.try_state::<AIOrchestrator>(),
            self.app.try_state::<ChatService>(),
        ) else {
            return true;
        };
        if !self.home.config().welcome_back_enabled || !ai.is_proactive_enabled() {
            return true;
        }
        let fullscreen = self
            .app
            .try_state::<crate::pet_power::PetPowerRuntime>()
            .is_some_and(|power| power.status().fullscreen);
        if fullscreen || ai.is_chat_busy() {
            return false;
        }
        let Ok(scope) = ai.desktop_admission_scope().await else {
            return false;
        };
        let behavior = ai.owners.character(&scope.0);
        let mut state = behavior.lock().await;
        if state.user_active_within(Duration::from_secs(60)) {
            // The user is already talking, so a greeting would interrupt.
            return true;
        }
        let instruction = welcome_instruction(
            waiting.absence,
            waiting.finished,
            waiting.failed,
            crate::desktop_heartbeat::time_of_day_context(),
        );
        let Some(request_id) = chat.submit_proactive_bound(instruction.clone(), scope.clone())
        else {
            return false;
        };
        state.last_proactive = std::time::Instant::now();
        state.last_activity = state.last_proactive;
        drop(state);
        tracing::info!(target: "companion", "greeting the user after an absence");
        let _ = emit(
            &self.app,
            ProactiveTrigger {
                trigger: "welcome_back".into(),
                character_id: scope.0,
                conversation_id: scope.1,
                client_request_id: request_id,
                idle_seconds: u64::try_from(waiting.absence.seconds).ok(),
                instruction,
            },
        );
        true
    }
}

fn read_last_seen(path: &std::path::Path) -> Option<i64> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_last_seen(path: &std::path::Path, seen: Option<i64>) {
    let Some(seen) = seen else { return };
    if let Err(error) = std::fs::write(path, seen.to_string()) {
        tracing::debug!(target: "companion", %error, "last seen time was not saved");
    }
}
