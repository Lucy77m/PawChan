// pattern: Imperative Shell
//! The workshop: files fed to the pet and the shelf that work and gifts become books on.

pub mod feeding;
pub mod shelf;

use crate::harness::protocol::{HarnessEvent, HarnessState};
use chrono::{DateTime, Datelike, Local};
use shelf::{object, ObjectKind, ObjectSource, Shelf, WorkshopMoment, WorkshopObject};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const SHELF_FILE: &str = "workshop/shelf.json";
/// A session with no tool use that ends quickly is a chat, not a piece of work.
const WORTH_A_BOOK_SECS: i64 = 60;
const MAX_OPEN_SESSIONS: usize = 64;

struct Session {
    started_at: i64,
    tools: u32,
}

struct State {
    shelf: Shelf,
    sessions: HashMap<(&'static str, String), Session>,
    /// The harness seen last, so related books come back first.
    latest_harness: Option<&'static str>,
    dreamed_this_absence: bool,
}

#[derive(Clone)]
pub struct Workshop {
    path: Arc<PathBuf>,
    state: Arc<Mutex<State>>,
}

fn load(path: &Path) -> Shelf {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Shelf::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        // Keep the unreadable file instead of overwriting it with an empty shelf.
        let kept = path.with_extension("unreadable.json");
        tracing::warn!(target: "workshop", %error, "the shelf could not be read and was set aside");
        let _ = std::fs::rename(path, kept);
        Shelf::default()
    })
}

fn save(path: &Path, shelf: &Shelf) -> Result<(), String> {
    let parent = path.parent().ok_or("The shelf has no folder")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let next = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec(shelf).map_err(|error| error.to_string())?;
    std::fs::write(&next, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&next, path).map_err(|error| error.to_string())
}

impl Workshop {
    pub fn open(app_data: &Path) -> Self {
        let path = app_data.join(SHELF_FILE);
        let shelf = load(&path);
        Self {
            path: Arc::new(path),
            state: Arc::new(Mutex::new(State {
                shelf,
                sessions: HashMap::new(),
                latest_harness: None,
                dreamed_this_absence: false,
            })),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn persist(&self, shelf: &Shelf) {
        if let Err(error) = save(&self.path, shelf) {
            tracing::warn!(target: "workshop", %error, "the shelf was not saved");
        }
    }

    pub fn objects(&self) -> Vec<WorkshopObject> {
        self.state().shelf.objects.clone()
    }

    pub fn remove(&self, id: &str) -> bool {
        let mut state = self.state();
        let removed = state.shelf.remove(id);
        if removed {
            self.persist(&state.shelf);
        }
        removed
    }

    /// A fed file becomes a book, a fed picture a keepsake. Only the file name is kept.
    pub fn record_fed(&self, kind: ObjectKind, name: &str, now: DateTime<Local>) {
        let mut state = self.state();
        state
            .shelf
            .add(object(kind, ObjectSource::Fed, name, now.timestamp()));
        self.persist(&state.shelf);
    }

    /// Follows a session and shelves a book when it finishes. Returns true when the shelf changed.
    pub fn observe_harness(&self, event: &HarnessEvent, now: DateTime<Local>) -> bool {
        let harness = event.harness.as_str();
        let key = (harness, event.session_id.clone());
        let mut state = self.state();
        state.latest_harness = Some(harness);
        match event.state {
            HarnessState::Idle | HarnessState::Error => {
                state.sessions.remove(&key);
                false
            }
            HarnessState::Done => {
                let Some(session) = state.sessions.remove(&key) else {
                    return false;
                };
                let duration = (now.timestamp() - session.started_at).max(0);
                if session.tools == 0 && duration < WORTH_A_BOOK_SECS {
                    return false;
                }
                let mut book = object(
                    ObjectKind::Book,
                    ObjectSource::Harness,
                    harness,
                    now.timestamp(),
                );
                book.duration_secs = u32::try_from(duration).unwrap_or(u32::MAX);
                book.tool_count = session.tools;
                state.shelf.add(book);
                self.persist(&state.shelf);
                true
            }
            other => {
                if state.sessions.len() >= MAX_OPEN_SESSIONS && !state.sessions.contains_key(&key) {
                    state.sessions.clear();
                }
                let session = state.sessions.entry(key).or_insert(Session {
                    started_at: now.timestamp(),
                    tools: 0,
                });
                if matches!(
                    other,
                    HarnessState::Reading | HarnessState::Coding | HarnessState::RunningTool
                ) {
                    session.tools = session.tools.saturating_add(1);
                }
                false
            }
        }
    }

    /// Dreams while the user is away. Returns true when the shelf changed.
    pub fn tick(&self, idle_secs: Option<i64>, now: DateTime<Local>) -> bool {
        let mut state = self.state();
        let Some(idle) = idle_secs else {
            return false;
        };
        if idle < shelf::DREAM_AFTER_SECS {
            if idle < crate::harness::presence::BACK_SECS {
                state.dreamed_this_absence = false;
            }
            return false;
        }
        if state.dreamed_this_absence {
            return false;
        }
        state.dreamed_this_absence = true;
        let roll = uuid::Uuid::new_v4().as_u128() as u32;
        let dreamed = state.shelf.dream(now.timestamp(), roll);
        if dreamed {
            self.persist(&state.shelf);
        }
        dreamed
    }

    /// A dream or an old book to mention, if this is a good time.
    pub fn take_moment(&self, now: DateTime<Local>) -> Option<WorkshopMoment> {
        let mut state = self.state();
        let group = state.latest_harness;
        let moment =
            state
                .shelf
                .take_moment(now.timestamp(), now.date_naive().num_days_from_ce(), group);
        if moment.is_some() {
            self.persist(&state.shelf);
        }
        moment
    }
}

#[cfg(test)]
mod tests;
