// pattern: Imperative Shell
//! File and database side of the companion home folder.
use crate::characters::instance_resource::validate_instance_id;
use crate::error::KokoroError;
use crate::harness::protocol::HarnessEvent;
use crate::markdown_memory::document::{
    self, digest, normalize_content, normalize_newlines, parse_partner, parse_soul, plan_memories,
    plan_soul, HomeChange, HomeLanguage, MemoryItem, MemoryMap, MemoryTier, Soul,
};
use crate::markdown_memory::journal::{
    render_day, summarize, DayRecord, Journal, NotebookDay, NotebookTotals, WorkClock,
};
use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};

const FOLDER: &str = "companion-home";
const CONFIG_FILE: &str = "companion_home.json";
const SOUL_FILE: &str = "soul.md";
const PARTNER_FILE: &str = "PARTNER.md";
const NOTEBOOK_FOLDER: &str = "notebook";
const SYNC_FILE: &str = ".sync.json";
const JOURNAL_FILE: &str = ".journal.json";
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_NOTE_CHARS: usize = 20_000;

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CompanionHomeConfig {
    /// Write `soul.md`, `PARTNER.md` and notebook pages to disk. Off until the
    /// user turns it on, because it puts memories into plain files.
    #[serde(default)]
    pub mirror_enabled: bool,
    /// Count chats, tasks and touches for the notebook.
    #[serde(default = "yes")]
    pub journal_enabled: bool,
    /// Let what happens in coding agents affect the companion's mood.
    #[serde(default = "yes")]
    pub mood_enabled: bool,
    /// Greet the user after a long absence. Also needs proactive messages.
    #[serde(default = "yes")]
    pub welcome_back_enabled: bool,
    #[serde(default)]
    pub language: HomeLanguage,
}

impl Default for CompanionHomeConfig {
    fn default() -> Self {
        Self {
            mirror_enabled: false,
            journal_enabled: true,
            mood_enabled: true,
            welcome_back_enabled: true,
            language: HomeLanguage::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum HomeFileState {
    Missing,
    Synced,
    /// The user changed the file and has not applied it yet.
    Pending,
    /// The managed markers are gone, or the file is too large or unreadable.
    Damaged,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct CompanionHomeStatus {
    pub config: CompanionHomeConfig,
    pub folder: String,
    pub soul: HomeFileState,
    pub partner: HomeFileState,
    pub changes: Vec<HomeChange>,
    /// Identifies exactly these changes, so nothing unseen is ever applied.
    pub fingerprint: String,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct NotebookView {
    /// Days with something to show, in date order.
    pub days: Vec<NotebookDay>,
    pub totals: NotebookTotals,
    pub today: String,
}

/// What PawChan last wrote, so a user's edit can be told from its own.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct SyncState {
    memories: Option<MemoryMap>,
    soul: Option<Soul>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    pub name: String,
    pub soul: Soul,
    pub memories: MemoryMap,
}

enum FileText {
    Missing,
    Text(String),
    Unusable,
}

struct Comparison {
    soul_file: FileText,
    partner_file: FileText,
    soul: HomeFileState,
    partner: HomeFileState,
    changes: Vec<HomeChange>,
}

#[derive(Default)]
struct JournalCache {
    journals: HashMap<String, (Journal, bool)>,
    clock: WorkClock,
}

struct Inner {
    app_data: PathBuf,
    config: StdMutex<CompanionHomeConfig>,
    journal: StdMutex<JournalCache>,
    /// Serializes every read-compare-write on the files.
    files: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct CompanionHome {
    inner: Arc<Inner>,
}

fn guard<T>(mutex: &StdMutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn io_error(context: &str, error: std::io::Error) -> KokoroError {
    KokoroError::Io(format!("{context}: {error}"))
}

impl CompanionHome {
    pub fn new(app_data: PathBuf) -> Self {
        let config = std::fs::read_to_string(app_data.join(CONFIG_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            inner: Arc::new(Inner {
                app_data,
                config: StdMutex::new(config),
                journal: StdMutex::default(),
                files: tokio::sync::Mutex::new(()),
            }),
        }
    }

    pub fn config(&self) -> CompanionHomeConfig {
        guard(&self.inner.config).clone()
    }

    pub fn set_config(&self, config: CompanionHomeConfig) -> Result<(), KokoroError> {
        let mut current = guard(&self.inner.config);
        let text = serde_json::to_string_pretty(&config)
            .map_err(|error| KokoroError::Internal(error.to_string()))?;
        write_atomic(&self.inner.app_data.join(CONFIG_FILE), &text)
            .map_err(|error| io_error("could not save the notebook settings", error))?;
        *current = config;
        Ok(())
    }

    /// Character ids come from imports too, so they never become a path as is.
    pub fn folder(&self, character_id: &str) -> PathBuf {
        let name = if validate_instance_id(character_id).is_ok() {
            character_id.to_string()
        } else {
            format!("id-{}", &digest(character_id)[..24])
        };
        self.inner.app_data.join(FOLDER).join(name)
    }

    /// Create the folder, refusing to follow a link out of the profile.
    fn prepare_folder(&self, character_id: &str) -> Result<PathBuf, KokoroError> {
        let root = self.inner.app_data.join(FOLDER);
        let folder = self.folder(character_id);
        let notebook = folder.join(NOTEBOOK_FOLDER);
        for path in [&root, &folder, &notebook] {
            if is_link(path) {
                return Err(KokoroError::Io(
                    "the companion home folder must not be a link".into(),
                ));
            }
            std::fs::create_dir_all(path)
                .map_err(|error| io_error("could not create the companion home folder", error))?;
        }
        // People may put the folder under Git; bookkeeping does not belong there.
        let ignore = root.join(".gitignore");
        if !ignore.exists() {
            let _ = write_atomic(&ignore, ".sync.json\n.journal.json\n");
        }
        Ok(folder)
    }

    fn compare(&self, folder: &Path, now: &Snapshot) -> Comparison {
        let state = read_state(folder);
        let soul_file = read_file(&folder.join(SOUL_FILE));
        let partner_file = read_file(&folder.join(PARTNER_FILE));
        let mut changes = Vec::new();
        let mut check = |file: &FileText, plan: &dyn Fn(&str) -> Option<Vec<HomeChange>>| match file
        {
            FileText::Missing => HomeFileState::Missing,
            FileText::Unusable => HomeFileState::Damaged,
            FileText::Text(text) => match plan(text) {
                None => HomeFileState::Damaged,
                Some(found) if found.is_empty() => HomeFileState::Synced,
                Some(found) => {
                    changes.extend(found);
                    HomeFileState::Pending
                }
            },
        };
        let soul = check(&soul_file, &|text| {
            let base = state.soul.as_ref().unwrap_or(&now.soul);
            Some(plan_soul(&parse_soul(text)?, base, &now.soul))
        });
        let partner = check(&partner_file, &|text| {
            let base = state.memories.as_ref().unwrap_or(&now.memories);
            Some(plan_memories(&parse_partner(text)?, base, &now.memories))
        });
        Comparison {
            soul_file,
            partner_file,
            soul,
            partner,
            changes,
        }
    }

    pub async fn status(
        &self,
        pool: &SqlitePool,
        character_id: &str,
    ) -> Result<CompanionHomeStatus, KokoroError> {
        let _files = self.inner.files.lock().await;
        let now = require_snapshot(pool, character_id).await?;
        let folder = self.folder(character_id);
        let compared = self.compare(&folder, &now);
        Ok(CompanionHomeStatus {
            config: self.config(),
            folder: folder.to_string_lossy().into_owned(),
            soul: compared.soul,
            partner: compared.partner,
            fingerprint: fingerprint(&compared.changes),
            changes: compared.changes,
        })
    }

    /// The changes the user has just confirmed. Fails when they are no longer
    /// the ones that were shown.
    pub(crate) async fn confirmed_changes(
        &self,
        pool: &SqlitePool,
        character_id: &str,
        shown: &str,
    ) -> Result<Vec<HomeChange>, KokoroError> {
        let _files = self.inner.files.lock().await;
        let now = require_snapshot(pool, character_id).await?;
        let changes = self.compare(&self.folder(character_id), &now).changes;
        if fingerprint(&changes) != shown {
            return Err(KokoroError::Validation(
                "the files changed in the meantime; review the changes again".into(),
            ));
        }
        Ok(changes)
    }

    /// Write what PawChan knows. Files with unapplied edits stay as they are.
    pub async fn sync(&self, pool: &SqlitePool, character_id: &str) -> Result<(), KokoroError> {
        if !self.config().mirror_enabled {
            return Ok(());
        }
        let _files = self.inner.files.lock().await;
        // A character deleted a moment ago must not get its folder back.
        let Some(now) = load_snapshot(pool, character_id).await? else {
            return Ok(());
        };
        let folder = self.prepare_folder(character_id)?;
        let compared = self.compare(&folder, &now);
        self.write_mirror(&folder, &now, &compared)?;
        if self.config().journal_enabled {
            let today = Local::now().date_naive();
            let chats = chats_by_day(pool, character_id).await?;
            for date in [today.pred_opt().unwrap_or(today), today] {
                self.write_day(&folder, character_id, date, &chats, None)?;
            }
        }
        Ok(())
    }

    fn write_mirror(
        &self,
        folder: &Path,
        now: &Snapshot,
        compared: &Comparison,
    ) -> Result<(), KokoroError> {
        let language = self.config().language;
        let mut state = read_state(folder);
        let before = serde_json::to_value(&state).ok();
        let next =
            |status, file: &FileText, new: String, update: &dyn Fn(&str) -> Option<String>| match (
                status, file,
            ) {
                (HomeFileState::Missing, _) => Some((new, true)),
                (HomeFileState::Synced, FileText::Text(text)) => update(text).map(|updated| {
                    let changed = &updated != text;
                    (updated, changed)
                }),
                _ => None,
            };
        let soul = next(
            compared.soul,
            &compared.soul_file,
            document::new_soul_file(&now.name, &now.soul, language),
            &|text| document::update_soul_file(text, &now.soul),
        );
        if let Some((text, changed)) = soul {
            if changed {
                write_file(&folder.join(SOUL_FILE), &text)?;
            }
            state.soul = Some(now.soul.clone());
        }
        let partner = next(
            compared.partner,
            &compared.partner_file,
            document::new_partner_file(&now.name, &now.memories, language),
            &|text| {
                document::replace_block(
                    text,
                    document::MEMORIES,
                    &document::render_memories(&now.memories, language),
                )
            },
        );
        if let Some((text, changed)) = partner {
            if changed {
                write_file(&folder.join(PARTNER_FILE), &text)?;
            }
            state.memories = Some(now.memories.clone());
        }
        if serde_json::to_value(&state).ok() != before {
            let text = serde_json::to_string(&state)
                .map_err(|error| KokoroError::Internal(error.to_string()))?;
            write_file(&folder.join(SYNC_FILE), &text)?;
        }
        Ok(())
    }

    /// Replace edited or damaged files with PawChan's version. The previous
    /// file stays next to it as a dated copy.
    pub async fn discard_edits(
        &self,
        pool: &SqlitePool,
        character_id: &str,
    ) -> Result<(), KokoroError> {
        {
            let _files = self.inner.files.lock().await;
            let now = require_snapshot(pool, character_id).await?;
            let folder = self.prepare_folder(character_id)?;
            let compared = self.compare(&folder, &now);
            let stamp = Local::now().format("%Y%m%d-%H%M%S%3f");
            for (name, state) in [(SOUL_FILE, compared.soul), (PARTNER_FILE, compared.partner)] {
                if matches!(state, HomeFileState::Pending | HomeFileState::Damaged) {
                    let path = folder.join(name);
                    if is_link(&path) {
                        return Err(KokoroError::Io(format!("{name} must not be a link")));
                    }
                    let backup = folder.join(name.replace(".md", &format!(".{stamp}.bak.md")));
                    std::fs::copy(&path, &backup)
                        .map_err(|error| io_error("could not keep a copy of the file", error))?;
                    // Text outside the markers survives when the file is intact.
                    let text = match read_file(&path) {
                        FileText::Text(text) if name == SOUL_FILE => {
                            document::update_soul_file(&text, &now.soul)
                        }
                        FileText::Text(text) if state == HomeFileState::Pending => {
                            document::replace_block(
                                &text,
                                document::MEMORIES,
                                &document::render_memories(&now.memories, self.config().language),
                            )
                        }
                        _ => None,
                    };
                    let text = text.unwrap_or_else(|| {
                        if name == SOUL_FILE {
                            document::new_soul_file(&now.name, &now.soul, self.config().language)
                        } else {
                            document::new_partner_file(
                                &now.name,
                                &now.memories,
                                self.config().language,
                            )
                        }
                    });
                    write_file(&path, &text)?;
                }
            }
            let refreshed = self.compare(&folder, &now);
            self.write_mirror(&folder, &now, &refreshed)?;
        }
        self.sync(pool, character_id).await
    }

    // ── notebook ────────────────────────────────────────

    fn with_journal<T>(
        &self,
        character_id: &str,
        run: impl FnOnce(&mut Journal, &mut WorkClock) -> (T, bool),
    ) -> T {
        let path = self.folder(character_id).join(JOURNAL_FILE);
        let mut cache = guard(&self.inner.journal);
        let JournalCache { journals, clock } = &mut *cache;
        let (journal, dirty) = journals.entry(character_id.to_string()).or_insert_with(|| {
            let journal = match read_file(&path) {
                FileText::Text(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                    tracing::warn!(target: "companion", %error, "notebook counts were unreadable");
                    let _ = std::fs::rename(&path, path.with_extension("json.bak"));
                    Journal::new()
                }),
                _ => Journal::new(),
            };
            (journal, false)
        });
        let (result, changed) = run(journal, clock);
        *dirty |= changed;
        result
    }

    pub(crate) fn record_event(
        &self,
        character_id: &str,
        event: &HarnessEvent,
        now: DateTime<Local>,
    ) {
        if self.config().journal_enabled {
            self.with_journal(character_id, |journal, clock| {
                ((), clock.record(journal, event, now))
            });
        }
    }

    pub fn record_touch(&self, character_id: &str) {
        if self.config().journal_enabled {
            let today = Local::now().date_naive();
            self.with_journal(character_id, |journal, _| {
                let day = journal.entry(today).or_default();
                day.touches = day.touches.saturating_add(1);
                ((), true)
            });
        }
    }

    /// Save counts that changed since the last call.
    pub(crate) async fn flush(&self) {
        let _files = self.inner.files.lock().await;
        let pending: Vec<(String, String)> = {
            let mut cache = guard(&self.inner.journal);
            cache
                .journals
                .iter_mut()
                .filter(|(_, (_, dirty))| *dirty)
                .filter_map(|(id, (journal, dirty))| {
                    *dirty = false;
                    Some((id.clone(), serde_json::to_string(journal).ok()?))
                })
                .collect()
        };
        for (id, text) in pending {
            let saved = self
                .prepare_folder(&id)
                .and_then(|folder| write_file(&folder.join(JOURNAL_FILE), &text));
            if let Err(error) = saved {
                tracing::warn!(target: "companion", %error, "notebook counts were not saved");
                if let Some((_, dirty)) = guard(&self.inner.journal).journals.get_mut(&id) {
                    *dirty = true;
                }
            }
        }
    }

    fn day_record(&self, character_id: &str, date: NaiveDate) -> Option<DayRecord> {
        self.with_journal(character_id, |journal, _| {
            (journal.get(&date).cloned(), false)
        })
    }

    pub async fn notebook(
        &self,
        pool: &SqlitePool,
        character_id: &str,
    ) -> Result<NotebookView, KokoroError> {
        let chats = chats_by_day(pool, character_id).await?;
        let records = self.with_journal(character_id, |journal, _| (journal.clone(), false));
        let mut dates: Vec<NaiveDate> = chats.keys().chain(records.keys()).copied().collect();
        dates.sort_unstable();
        dates.dedup();
        let days: Vec<NotebookDay> = dates
            .into_iter()
            .map(|date| {
                let count = chats.get(&date).copied().unwrap_or_default();
                NotebookDay::new(date, count, records.get(&date))
            })
            .filter(|day| !day.is_empty())
            .collect();
        Ok(NotebookView {
            totals: summarize(&days),
            days,
            today: Local::now().date_naive().to_string(),
        })
    }

    pub async fn note(&self, character_id: &str, date: &str) -> Result<String, KokoroError> {
        let date = parse_date(date)?;
        let _files = self.inner.files.lock().await;
        match read_file(&day_path(&self.folder(character_id), date)) {
            FileText::Missing => Ok(String::new()),
            FileText::Text(text) => document::block(&text, document::NOTE)
                .map(str::to_string)
                .ok_or_else(damaged_page),
            FileText::Unusable => Err(damaged_page()),
        }
    }

    /// A note is the user's own text, so it is written even without mirroring.
    pub async fn save_note(
        &self,
        pool: &SqlitePool,
        character_id: &str,
        date: &str,
        note: &str,
    ) -> Result<(), KokoroError> {
        let date = parse_date(date)?;
        if note.chars().count() > MAX_NOTE_CHARS {
            return Err(KokoroError::Validation("the note is too long".into()));
        }
        let _files = self.inner.files.lock().await;
        require_snapshot(pool, character_id).await?;
        let chats = chats_by_day(pool, character_id).await?;
        let folder = self.prepare_folder(character_id)?;
        self.write_day(&folder, character_id, date, &chats, Some(note))
    }

    fn write_day(
        &self,
        folder: &Path,
        character_id: &str,
        date: NaiveDate,
        chats: &BTreeMap<NaiveDate, u32>,
        note: Option<&str>,
    ) -> Result<(), KokoroError> {
        let count = chats.get(&date).copied().unwrap_or_default();
        let day = NotebookDay::new(date, count, self.day_record(character_id, date).as_ref());
        let language = self.config().language;
        let path = day_path(folder, date);
        let summary = render_day(&day, language);
        let (previous, next) = match read_file(&path) {
            FileText::Missing if note.is_none() && day.is_empty() => return Ok(()),
            FileText::Missing => (
                None,
                Some(document::new_day_file(
                    &day.date,
                    &summary,
                    note.unwrap_or_default(),
                    language,
                )),
            ),
            FileText::Text(text) => {
                let next =
                    document::replace_block(&text, document::DAY, &summary).and_then(|updated| {
                        match note {
                            Some(note) => document::set_note(&updated, note),
                            None => Some(updated),
                        }
                    });
                (Some(text), next)
            }
            FileText::Unusable => (None, None),
        };
        match next {
            Some(next) if previous.as_ref() != Some(&next) => write_file(&path, &next),
            Some(_) => Ok(()),
            // Automatic updates leave a page alone that the user rearranged.
            None if note.is_none() => Ok(()),
            None => Err(damaged_page()),
        }
    }

    /// Deleting a character deletes its home, like its memories and chats.
    pub async fn forget_character(&self, character_id: &str) {
        let _files = self.inner.files.lock().await;
        guard(&self.inner.journal).journals.remove(character_id);
        let folder = self.folder(character_id);
        if !folder.exists() || is_link(&folder) || is_link(&self.inner.app_data.join(FOLDER)) {
            return;
        }
        if let Err(error) = std::fs::remove_dir_all(&folder) {
            tracing::warn!(target: "companion", %error, "the companion home was not removed");
        }
    }
}

fn fingerprint(changes: &[HomeChange]) -> String {
    digest(&serde_json::to_string(changes).unwrap_or_default())
}

fn damaged_page() -> KokoroError {
    KokoroError::Validation(
        "PawChan's markers are missing from this notebook page, so it was left alone".into(),
    )
}

fn parse_date(date: &str) -> Result<NaiveDate, KokoroError> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .filter(|date| (2000..=2999).contains(&date.year()))
        .ok_or_else(|| KokoroError::Validation("invalid notebook date".into()))
}

fn day_path(folder: &Path, date: NaiveDate) -> PathBuf {
    folder.join(NOTEBOOK_FOLDER).join(format!("{date}.md"))
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn read_file(path: &Path) -> FileText {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => FileText::Missing,
        Ok(meta) if meta.is_file() && meta.len() <= MAX_FILE_BYTES => {
            match std::fs::read_to_string(path) {
                Ok(text) => {
                    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                    FileText::Text(normalize_newlines(text))
                }
                Err(_) => FileText::Unusable,
            }
        }
        _ => FileText::Unusable,
    }
}

fn read_state(folder: &Path) -> SyncState {
    match read_file(&folder.join(SYNC_FILE)) {
        FileText::Text(text) => serde_json::from_str(&text).unwrap_or_default(),
        _ => SyncState::default(),
    }
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| std::io::Error::other("the file has no folder"))?;
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn write_file(path: &Path, text: &str) -> Result<(), KokoroError> {
    if is_link(path) {
        return Err(KokoroError::Io("the file must not be a link".into()));
    }
    write_atomic(path, text).map_err(|error| io_error("could not write the file", error))
}

async fn require_snapshot(pool: &SqlitePool, character_id: &str) -> Result<Snapshot, KokoroError> {
    load_snapshot(pool, character_id)
        .await?
        .ok_or_else(|| KokoroError::NotFound("character not found".into()))
}

pub(crate) async fn load_snapshot(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<Option<Snapshot>, KokoroError> {
    let Some((name, persona, nickname, examples)) =
        sqlx::query_as::<_, (String, String, String, String)>(
            "SELECT name, persona, user_nickname, example_dialogue FROM characters WHERE id = ?",
        )
        .bind(character_id)
        .fetch_optional(pool)
        .await?
    else {
        return Ok(None);
    };
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, content, tier FROM memories \
         WHERE character_id = ? AND status = 'active' AND tier != 'invalidated' ORDER BY id",
    )
    .bind(character_id)
    .fetch_all(pool)
    .await?;
    let memories = rows
        .into_iter()
        .map(|(id, content, tier)| {
            let item = MemoryItem {
                content: normalize_content(&content),
                tier: MemoryTier::from_db(&tier),
            };
            (id, item)
        })
        .filter(|(_, item)| !item.content.is_empty())
        .collect();
    Ok(Some(Snapshot {
        name,
        soul: Soul {
            persona,
            nickname,
            examples,
        }
        .normalized(),
        memories,
    }))
}

/// Messages the user sent, per local day.
async fn chats_by_day(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<BTreeMap<NaiveDate, u32>, KokoroError> {
    let rows = sqlx::query_as::<_, (Option<String>, i64)>(
        "SELECT date(message.created_at, 'localtime') AS day, COUNT(*) \
         FROM conversation_messages AS message \
         JOIN conversations ON conversations.id = message.conversation_id \
         WHERE conversations.character_id = ? AND message.role = 'user' GROUP BY day",
    )
    .bind(character_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(day, count)| {
            let day = NaiveDate::parse_from_str(&day?, "%Y-%m-%d").ok()?;
            Some((day, u32::try_from(count).unwrap_or(u32::MAX)))
        })
        .collect())
}

#[cfg(test)]
mod tests;
