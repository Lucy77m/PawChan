// pattern: Mixed (pure glob matching + policy persistence + debounced Tauri automation)
//! Active-model persona routing: matches the harness `model_name` against
//! character package `harness_matchers` (plus an optional local
//! `harness/model-map.json`) and switches the active character through the
//! backend activation owner. The user can lock their 本命 character or disable
//! auto-follow at any time.
use crate::characters::manifest::{is_valid_harness_matcher, CharacterRuntimeProfile};
use crate::error::KokoroError;
use crate::harness::protocol::{HarnessKind, HarnessStateSnapshot};
use crate::harness::events::{HarnessPersonaUpdated};
use crate::ipc::events::CharacterRuntimeCommitted;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::Manager;

pub const AUTO_SWITCH_DEBOUNCE: Duration = Duration::from_millis(900);
const MAX_LOCKED_CHARACTER_ID_CHARS: usize = 128;

fn default_auto_switch_enabled() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct HarnessPersonaPolicy {
    #[serde(default = "default_auto_switch_enabled")]
    pub auto_switch_enabled: bool,
    #[serde(default)]
    pub locked_character_id: Option<String>,
}

impl Default for HarnessPersonaPolicy {
    fn default() -> Self {
        Self {
            auto_switch_enabled: true,
            locked_character_id: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterMatcher {
    pub character_id: String,
    pub patterns: Vec<String>,
}

pub fn persona_policy_path(app_data: &Path) -> PathBuf {
    app_data.join("harness").join("persona.json")
}

pub fn model_map_path(app_data: &Path) -> PathBuf {
    app_data.join("harness").join("model-map.json")
}

pub fn load_persona_policy(path: &Path) -> HarnessPersonaPolicy {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

pub fn save_persona_policy(path: &Path, policy: &HarnessPersonaPolicy) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_vec_pretty(policy)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    let temp_path = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&temp_path, payload)?;
    if let Err(error) = std::fs::rename(&temp_path, path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    Ok(())
}

/// Decides whether an observed model event should trigger an automatic
/// character switch. Returns the target character id when a switch is needed.
pub fn resolve_auto_switch_target(
    policy: &HarnessPersonaPolicy,
    current_character_id: Option<&str>,
    model_name: Option<&str>,
    harness: Option<HarnessKind>,
    matchers: &[CharacterMatcher],
) -> Option<String> {
    if !policy.auto_switch_enabled || policy.locked_character_id.is_some() {
        return None;
    }
    let target = match_character_for_model(model_name, harness, matchers)?;
    if current_character_id == Some(target.as_str()) {
        return None;
    }
    Some(target)
}

/// Resolves the best matching character for a model name. Exact model matches
/// beat wildcard prefixes and longer literal patterns beat shorter ones; ties
/// resolve by smallest character id so the result is deterministic.
pub fn match_character_for_model(
    model_name: Option<&str>,
    harness: Option<HarnessKind>,
    matchers: &[CharacterMatcher],
) -> Option<String> {
    let model = model_name.map(str::trim).filter(|value| !value.is_empty());
    let mut best: Option<(i32, &str)> = None;
    for matcher in matchers {
        let score = matcher
            .patterns
            .iter()
            .filter_map(|pattern| pattern_score(pattern, model, harness))
            .max();
        let Some(score) = score else {
            continue;
        };
        let replace = match best {
            None => true,
            Some((best_score, best_id)) => {
                score > best_score || (score == best_score && matcher.character_id.as_str() < best_id)
            }
        };
        if replace {
            best = Some((score, matcher.character_id.as_str()));
        }
    }
    best.map(|(_, id)| id.to_string())
}

fn pattern_score(pattern: &str, model: Option<&str>, harness: Option<HarnessKind>) -> Option<i32> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return None;
    }
    if let Some(harness_pattern) = pattern.strip_prefix("harness:") {
        let harness = harness?;
        let kind = harness.as_str();
        let wildcard = harness_pattern.contains('*') || harness_pattern.contains('?');
        let matches = if wildcard {
            glob_match(harness_pattern, kind)
        } else {
            harness_pattern.eq_ignore_ascii_case(kind)
                || HarnessKind::parse(harness_pattern) == Some(harness)
        };
        if !matches {
            return None;
        }
        let literal = harness_pattern
            .chars()
            .filter(|ch| *ch != '*' && *ch != '?')
            .count() as i32;
        return Some(2_000 + literal * 10 + if wildcard { 0 } else { 2_000 });
    }
    let model = model?;
    if !glob_match(pattern, model) {
        return None;
    }
    let wildcard = pattern.contains('*') || pattern.contains('?');
    let literal = pattern
        .chars()
        .filter(|ch| *ch != '*' && *ch != '?')
        .count() as i32;
    let prefix = pattern
        .split('*')
        .next()
        .unwrap_or_default()
        .chars()
        .count() as i32;
    Some(if wildcard {
        500 + literal * 20 + prefix * 5
    } else {
        20_000 + literal * 10
    })
}

fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let value: Vec<char> = value.to_ascii_lowercase().chars().collect();
    let (mut pattern_index, mut value_index, mut star, mut mark) = (0, 0, None, 0);
    while value_index < value.len() {
        if pattern_index < pattern.len()
            && (pattern[pattern_index] == '?' || pattern[pattern_index] == value[value_index])
        {
            pattern_index += 1;
            value_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == '*' {
            star = Some(pattern_index);
            mark = value_index;
            pattern_index += 1;
        } else if let Some(star_index) = star {
            pattern_index = star_index + 1;
            mark += 1;
            value_index = mark;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == '*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

struct PersonaRuntimeInner {
    app: tauri::AppHandle,
    app_data: PathBuf,
    policy_path: PathBuf,
    policy: RwLock<HarnessPersonaPolicy>,
    generation: AtomicU64,
    last_observed: Mutex<Option<(String, Option<HarnessKind>)>>,
    apply_lock: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct HarnessPersonaRuntime {
    inner: Arc<PersonaRuntimeInner>,
}

impl HarnessPersonaRuntime {
    pub fn new(app: tauri::AppHandle, app_data: PathBuf) -> Self {
        let policy_path = persona_policy_path(&app_data);
        let policy = load_persona_policy(&policy_path);
        Self {
            inner: Arc::new(PersonaRuntimeInner {
                app,
                app_data,
                policy_path,
                policy: RwLock::new(policy),
                generation: AtomicU64::new(0),
                last_observed: Mutex::new(None),
                apply_lock: tokio::sync::Mutex::new(()),
            }),
        }
    }

    pub fn policy(&self) -> HarnessPersonaPolicy {
        self.inner.policy.read().unwrap().clone()
    }

    fn persist_policy(&self, policy: &HarnessPersonaPolicy) -> Result<(), KokoroError> {
        save_persona_policy(&self.inner.policy_path, policy)
            .map_err(|error| KokoroError::Io(format!("failed to save harness persona policy: {error}")))
    }

    fn publish_policy(&self, policy: HarnessPersonaPolicy) -> Result<HarnessPersonaPolicy, KokoroError> {
        if let Err(error) = crate::ipc::wire::emit(&self.inner.app, HarnessPersonaUpdated(policy.clone())) {
            tracing::debug!(target: "harness", %error, "failed to emit harness persona policy update");
        }
        Ok(policy)
    }

    pub fn set_lock(&self, character_id: Option<String>) -> Result<HarnessPersonaPolicy, KokoroError> {
        let locked_character_id = match character_id {
            Some(id) => {
                let trimmed = id.trim().to_string();
                if trimmed.is_empty()
                    || trimmed.chars().count() > MAX_LOCKED_CHARACTER_ID_CHARS
                    || trimmed.chars().any(|ch| ch.is_control())
                {
                    return Err(KokoroError::Validation("invalid locked character id".into()));
                }
                Some(trimmed)
            }
            None => None,
        };
        let policy = {
            let mut current = self.inner.policy.write().unwrap();
            current.locked_character_id = locked_character_id;
            current.clone()
        };
        self.persist_policy(&policy)?;
        *self.inner.last_observed.lock().unwrap() = None;
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        self.publish_policy(policy)
    }

    pub fn set_auto_switch(&self, enabled: bool) -> Result<HarnessPersonaPolicy, KokoroError> {
        let policy = {
            let mut current = self.inner.policy.write().unwrap();
            current.auto_switch_enabled = enabled;
            current.clone()
        };
        self.persist_policy(&policy)?;
        *self.inner.last_observed.lock().unwrap() = None;
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        self.publish_policy(policy)
    }

    /// Called from the harness event sink on every state snapshot. Events are
    /// debounced so rapid tool-call bursts only trigger one evaluation.
    pub fn observe(&self, snapshot: &HarnessStateSnapshot) {
        let Some(model) = snapshot
            .model_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return;
        };
        let observation = (model.to_string(), snapshot.harness);
        {
            let mut last = self.inner.last_observed.lock().unwrap();
            if last.as_ref() == Some(&observation) {
                return;
            }
            *last = Some(observation.clone());
        }
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let runtime = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(AUTO_SWITCH_DEBOUNCE).await;
            if runtime.inner.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            if let Err(error) = runtime.apply_for_model(&observation.0, observation.1).await {
                tracing::warn!(target: "harness", %error, "automatic persona switch failed");
            }
        });
    }

    /// Re-evaluates the current snapshot after a policy change so unlocking or
    /// enabling auto-follow takes effect without waiting for a new model event.
    pub fn refresh_from_snapshot(&self, snapshot: &HarnessStateSnapshot) {
        *self.inner.last_observed.lock().unwrap() = None;
        self.observe(snapshot);
    }

    async fn apply_for_model(
        &self,
        model: &str,
        harness: Option<HarnessKind>,
    ) -> Result<(), KokoroError> {
        let _guard = self.inner.apply_lock.lock().await;
        let policy = self.policy();
        if !policy.auto_switch_enabled || policy.locked_character_id.is_some() {
            return Ok(());
        }
        let app = self.inner.app.clone();
        let Some(orchestrator) = app.try_state::<crate::ai::context::AIOrchestrator>() else {
            return Ok(());
        };
        let Some(coordinator) = app.try_state::<crate::characters::activation::ActivationCoordinator>() else {
            return Ok(());
        };
        let matchers = load_character_matchers(&orchestrator.db, &self.inner.app_data).await?;
        let current_id = orchestrator.get_character_id().await;
        let Some(target) = resolve_auto_switch_target(
            &policy,
            Some(current_id.as_str()),
            Some(model),
            harness,
            &matchers,
        ) else {
            return Ok(());
        };
        tracing::info!(
            target: "harness",
            model,
            from = %current_id,
            to = %target,
            "auto-switching character for active model"
        );
        let committed = crate::commands::characters::activate_character_for_harness(
            &coordinator,
            &orchestrator,
            &self.inner.app_data,
            &target,
        )
        .await?;
        if let Err(error) = crate::ipc::wire::emit(&app, CharacterRuntimeCommitted(committed)) {
            tracing::debug!(target: "harness", %error, "failed to emit auto-switch character runtime");
        }
        Ok(())
    }
}

pub async fn load_character_matchers(
    pool: &SqlitePool,
    app_data: &Path,
) -> Result<Vec<CharacterMatcher>, KokoroError> {
    let rows = sqlx::query("SELECT id, runtime_profile_json FROM characters ORDER BY id ASC")
        .fetch_all(pool)
        .await?;
    let mut known_ids = HashSet::new();
    let mut matchers = Vec::new();
    for row in rows {
        let id: String = row.try_get("id")?;
        let runtime_json: String = row.try_get("runtime_profile_json")?;
        known_ids.insert(id.clone());
        match serde_json::from_str::<CharacterRuntimeProfile>(&runtime_json) {
            Ok(profile) if !profile.harness_matchers.is_empty() => {
                let patterns: Vec<String> = profile
                    .harness_matchers
                    .into_iter()
                    .filter(|pattern| is_valid_harness_matcher(pattern))
                    .collect();
                if !patterns.is_empty() {
                    matchers.push(CharacterMatcher {
                        character_id: id,
                        patterns,
                    });
                }
            }
            Ok(_) => {}
            Err(error) => {
                tracing::debug!(target: "harness", %id, %error, "skipping invalid character runtime profile for model matching");
            }
        }
    }
    if let Ok(content) = std::fs::read_to_string(model_map_path(app_data)) {
        match serde_json::from_str::<HashMap<String, String>>(&content) {
            Ok(map) => {
                for (pattern, character_id) in map {
                    let pattern = pattern.trim().to_string();
                    let character_id = character_id.trim().to_string();
                    if is_valid_harness_matcher(&pattern) && known_ids.contains(&character_id) {
                        matchers.push(CharacterMatcher {
                            character_id,
                            patterns: vec![pattern],
                        });
                    }
                }
            }
            Err(error) => {
                tracing::warn!(target: "harness", %error, "ignoring invalid harness/model-map.json");
            }
        }
    }
    Ok(matchers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matcher(id: &str, patterns: &[&str]) -> CharacterMatcher {
        CharacterMatcher {
            character_id: id.into(),
            patterns: patterns.iter().map(|pattern| (*pattern).to_string()).collect(),
        }
    }

    #[test]
    fn matches_model_globs_case_insensitively() {
        let matchers = vec![
            matcher("whale", &["deepseek*"]),
            matcher("dragon", &["gpt*", "codex*"]),
            matcher("cat", &["gemini-*"]),
            matcher("claude", &["claude-*"]),
        ];
        assert_eq!(
            match_character_for_model(Some("DeepSeek-V4-Pro"), None, &matchers).as_deref(),
            Some("whale")
        );
        assert_eq!(
            match_character_for_model(Some("gpt-5-codex"), None, &matchers).as_deref(),
            Some("dragon")
        );
        assert_eq!(
            match_character_for_model(Some("codex-mini"), None, &matchers).as_deref(),
            Some("dragon")
        );
        assert_eq!(
            match_character_for_model(Some("gemini-2.5-pro"), None, &matchers).as_deref(),
            Some("cat")
        );
        assert_eq!(
            match_character_for_model(Some("claude-sonnet-4"), None, &matchers).as_deref(),
            Some("claude")
        );
        assert_eq!(match_character_for_model(Some("llama-3"), None, &matchers), None);
        assert_eq!(match_character_for_model(None, None, &matchers), None);
    }

    #[test]
    fn prefers_exact_and_longer_patterns_with_deterministic_ties() {
        let matchers = vec![
            matcher("generic", &["*"]),
            matcher("deepseek", &["deepseek*"]),
            matcher("deepseek-pro", &["deepseek-*pro*"]),
            matcher("exact", &["deepseek-v4-pro"]),
        ];
        assert_eq!(
            match_character_for_model(Some("deepseek-v4-pro"), None, &matchers).as_deref(),
            Some("exact")
        );
        assert_eq!(
            match_character_for_model(Some("deepseek-chat-pro"), None, &matchers).as_deref(),
            Some("deepseek-pro")
        );
        assert_eq!(
            match_character_for_model(Some("deepseek-chat"), None, &matchers).as_deref(),
            Some("deepseek")
        );
        assert_eq!(
            match_character_for_model(Some("something-else"), None, &matchers).as_deref(),
            Some("generic")
        );
        let tied = vec![matcher("b", &["gpt*"]), matcher("a", &["gpt-*"])];
        assert_eq!(
            match_character_for_model(Some("gpt-5"), None, &tied).as_deref(),
            Some("a")
        );
    }

    #[test]
    fn supports_question_mark_and_harness_patterns() {
        let matchers = vec![
            matcher("claude", &["harness:claude-code"]),
            matcher("codex", &["harness:codex"]),
            matcher("v4", &["deepseek-v?-*"]),
        ];
        assert_eq!(
            match_character_for_model(Some("whatever"), Some(HarnessKind::ClaudeCode), &matchers)
                .as_deref(),
            Some("claude")
        );
        assert_eq!(
            match_character_for_model(Some("deepseek-v4-chat"), None, &matchers).as_deref(),
            Some("v4")
        );
        assert_eq!(
            match_character_for_model(Some("deepseek-v10-chat"), None, &matchers),
            None
        );
    }

    #[test]
    fn policy_respects_lock_and_auto_switch_toggle() {
        let matchers = vec![matcher("whale", &["deepseek*"])];
        let policy = HarnessPersonaPolicy::default();
        assert_eq!(
            resolve_auto_switch_target(&policy, Some("kokoro"), Some("deepseek-v4"), None, &matchers)
                .as_deref(),
            Some("whale")
        );
        assert_eq!(
            resolve_auto_switch_target(&policy, Some("whale"), Some("deepseek-v4"), None, &matchers),
            None
        );
        let locked = HarnessPersonaPolicy {
            locked_character_id: Some("kokoro".into()),
            ..HarnessPersonaPolicy::default()
        };
        assert_eq!(
            resolve_auto_switch_target(&locked, Some("kokoro"), Some("deepseek-v4"), None, &matchers),
            None
        );
        let disabled = HarnessPersonaPolicy {
            auto_switch_enabled: false,
            ..HarnessPersonaPolicy::default()
        };
        assert_eq!(
            resolve_auto_switch_target(&disabled, Some("kokoro"), Some("deepseek-v4"), None, &matchers),
            None
        );
    }

    #[test]
    fn policy_file_roundtrips_and_defaults_missing_fields() {
        let directory = tempfile::tempdir().unwrap();
        let path = persona_policy_path(directory.path());
        assert_eq!(load_persona_policy(&path), HarnessPersonaPolicy::default());
        let policy = HarnessPersonaPolicy {
            auto_switch_enabled: false,
            locked_character_id: Some("kokoro".into()),
        };
        save_persona_policy(&path, &policy).unwrap();
        assert_eq!(load_persona_policy(&path), policy);
        std::fs::write(&path, r#"{"locked_character_id":"mio"}"#).unwrap();
        let loaded = load_persona_policy(&path);
        assert!(loaded.auto_switch_enabled);
        assert_eq!(loaded.locked_character_id.as_deref(), Some("mio"));
    }

    #[tokio::test]
    async fn loads_matchers_from_character_profiles_and_local_model_map() {
        let orchestrator = crate::ai::context::AIOrchestrator::new("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO characters (id, name, runtime_profile_json) VALUES (?, ?, ?)",
        )
        .bind("whale")
        .bind("Whale")
        .bind(r#"{"harness_matchers":["deepseek*"]}"#)
        .execute(&orchestrator.db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO characters (id, name) VALUES (?, ?)")
            .bind("other")
            .bind("Other")
            .execute(&orchestrator.db)
            .await
            .unwrap();

        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            match_character_for_model(
                Some("deepseek-v4"),
                None,
                &load_character_matchers(&orchestrator.db, directory.path())
                    .await
                    .unwrap()
            )
            .as_deref(),
            Some("whale")
        );

        std::fs::create_dir_all(directory.path().join("harness")).unwrap();
        std::fs::write(
            model_map_path(directory.path()),
            r#"{"gpt-5*":"other","claude*":"missing-character"}"#,
        )
        .unwrap();
        let matchers = load_character_matchers(&orchestrator.db, directory.path())
            .await
            .unwrap();
        assert_eq!(
            match_character_for_model(Some("gpt-5-codex"), None, &matchers).as_deref(),
            Some("other")
        );
        assert_eq!(
            match_character_for_model(Some("claude-sonnet-4"), None, &matchers),
            None
        );
    }
}
