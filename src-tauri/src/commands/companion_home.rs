// pattern: Imperative Shell
//! IPC commands for the companion's Markdown home, its notebook and its mood.
use crate::ai::context::AIOrchestrator;
use crate::ai::memory::MemoryManager;
use crate::characters::activation::ActivationCoordinator;
use crate::commands::characters::{
    activate_character_for_package_removal, update_character_with_resources_in_pool,
    UpdateCharacterRequest,
};
use crate::error::KokoroError;
use crate::harness::companion::CompanionRuntime;
use crate::harness::mood::{CompanionMood, SharedMood};
use crate::ipc::events::CharacterRuntimeCommitted;
use crate::ipc::wire::{emit, Response};
use crate::markdown_memory::document::{HomeChange, MemoryTier, Soul};
use crate::markdown_memory::home::{load_snapshot, CompanionHomeStatus, NotebookView};
use crate::markdown_memory::{CompanionHome, CompanionHomeConfig};
use crate::utils::paths::try_app_data_dir;
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Serialize, specta::Type)]
pub struct ApplyHomeResult {
    pub applied: u32,
    /// Readable reasons for changes that did not work. Their text stays in the
    /// file, so the user can try again.
    pub failed: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn get_companion_home(
    character_id: String,
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
) -> Result<Response<CompanionHomeStatus>, KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "home-status")?;
    home.status(&state.db, &character_id).await.map(Response)
}

#[tauri::command]
#[specta::specta]
pub async fn set_companion_home_config(
    character_id: String,
    config: CompanionHomeConfig,
    home: State<'_, CompanionHome>,
    runtime: State<'_, CompanionRuntime>,
    state: State<'_, AIOrchestrator>,
) -> Result<Response<CompanionHomeStatus>, KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "home-config")?;
    home.set_config(config)?;
    runtime.publish_mood();
    home.sync(&state.db, &character_id).await?;
    home.status(&state.db, &character_id).await.map(Response)
}

/// Apply the edits the user has just reviewed.
#[tauri::command]
#[specta::specta]
pub async fn apply_companion_home_changes(
    character_id: String,
    fingerprint: String,
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
    coordinator: State<'_, ActivationCoordinator>,
    app: AppHandle,
) -> Result<ApplyHomeResult, KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "home-apply")?;
    let changes = home
        .confirmed_changes(&state.db, &character_id, &fingerprint)
        .await?;
    let (soul, memories): (Vec<_>, Vec<_>) = changes
        .into_iter()
        .partition(|change| matches!(change, HomeChange::EditSoul { .. }));
    let mut result = ApplyHomeResult {
        applied: 0,
        failed: Vec::new(),
    };
    for change in memories {
        match apply_memory_change(&state.memory_manager, &state.db, &character_id, change).await {
            Ok(()) => result.applied += 1,
            Err(error) => result.failed.push(error.to_string()),
        }
    }
    if !soul.is_empty() {
        let count = soul.len() as u32;
        match apply_soul(&state.db, &character_id, soul).await {
            Ok(()) => {
                result.applied += count;
                // Same owner as every other activation, so the prompt, voice
                // and model change together.
                if state.get_character_id().await == character_id {
                    match activate_character_for_package_removal(
                        &coordinator,
                        &state,
                        &try_app_data_dir()?,
                        &character_id,
                    )
                    .await
                    {
                        Ok(committed) => {
                            let _ = emit(&app, CharacterRuntimeCommitted(committed));
                        }
                        Err(error) => result.failed.push(error.to_string()),
                    }
                }
            }
            Err(error) => result.failed.push(error.to_string()),
        }
    }
    home.sync(&state.db, &character_id).await?;
    Ok(result)
}

#[tauri::command]
#[specta::specta]
pub async fn discard_companion_home_edits(
    character_id: String,
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
) -> Result<Response<CompanionHomeStatus>, KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "home-discard")?;
    home.discard_edits(&state.db, &character_id).await?;
    home.status(&state.db, &character_id).await.map(Response)
}

#[tauri::command]
#[specta::specta]
pub async fn open_companion_home(
    character_id: String,
    home: State<'_, CompanionHome>,
    app: AppHandle,
) -> Result<(), KokoroError> {
    let folder = home.folder(&character_id);
    if !folder.is_dir() {
        return Err(KokoroError::NotFound(
            "the folder does not exist yet".into(),
        ));
    }
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| KokoroError::Io(error.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn get_notebook(
    character_id: String,
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
) -> Result<Response<NotebookView>, KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "notebook")?;
    home.notebook(&state.db, &character_id).await.map(Response)
}

#[tauri::command]
#[specta::specta]
pub async fn get_notebook_note(
    character_id: String,
    date: String,
    home: State<'_, CompanionHome>,
) -> Result<String, KokoroError> {
    home.note(&character_id, &date).await
}

#[tauri::command]
#[specta::specta]
pub async fn save_notebook_note(
    character_id: String,
    date: String,
    note: String,
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
) -> Result<(), KokoroError> {
    let _operation = crate::ipc::admit_in(&state.lifecycle, "companion", "notebook-note")?;
    home.save_note(&state.db, &character_id, &date, &note).await
}

/// The user patted or poked the pet.
#[tauri::command]
#[specta::specta]
pub async fn record_companion_touch(
    home: State<'_, CompanionHome>,
    state: State<'_, AIOrchestrator>,
) -> Result<(), KokoroError> {
    home.record_touch(&state.get_character_id().await);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn get_companion_mood(
    home: State<'_, CompanionHome>,
    mood: State<'_, SharedMood>,
) -> Result<Response<Option<CompanionMood>>, KokoroError> {
    Ok(Response(
        mood.current().filter(|_| home.config().mood_enabled),
    ))
}

async fn apply_memory_change(
    manager: &MemoryManager,
    pool: &SqlitePool,
    character_id: &str,
    change: HomeChange,
) -> Result<(), KokoroError> {
    let failed = |error: anyhow::Error| match error.downcast::<KokoroError>() {
        Ok(error) => error,
        Err(error) => KokoroError::Database(error.to_string()),
    };
    match change {
        HomeChange::AddMemory { content, tier, .. } => manager
            .add_memory_with_importance(&content, character_id, tier.default_importance())
            .await
            .map_err(failed),
        HomeChange::EditMemory {
            id, after, tier, ..
        } => {
            // Listing shows a decayed importance; an edit must keep the stored one.
            let importance: Option<f64> = sqlx::query_scalar(
                "SELECT importance FROM memories WHERE id = ? AND character_id = ?",
            )
            .bind(id)
            .bind(character_id)
            .fetch_optional(pool)
            .await?
            .flatten();
            manager
                .update_memory(
                    id,
                    character_id,
                    &after,
                    importance.unwrap_or(tier.default_importance()),
                )
                .await
                .map_err(failed)?;
            move_memory(manager, id, character_id, tier)
                .await
                .map_err(failed)
        }
        HomeChange::MoveMemory { id, tier, .. } => move_memory(manager, id, character_id, tier)
            .await
            .map_err(failed),
        HomeChange::ForgetMemory { id, .. } => manager
            .delete_memory(id, character_id)
            .await
            .map_err(failed),
        HomeChange::EditSoul { .. } => Ok(()),
    }
}

async fn move_memory(
    manager: &MemoryManager,
    id: i64,
    character_id: &str,
    tier: MemoryTier,
) -> anyhow::Result<()> {
    manager
        .update_memory_tier(id, character_id, tier.as_str())
        .await
}

async fn apply_soul(
    pool: &SqlitePool,
    character_id: &str,
    changes: Vec<HomeChange>,
) -> Result<(), KokoroError> {
    let snapshot = load_snapshot(pool, character_id)
        .await?
        .ok_or_else(|| KokoroError::NotFound("character not found".into()))?;
    let source_format: String =
        sqlx::query_scalar("SELECT source_format FROM characters WHERE id = ?")
            .bind(character_id)
            .fetch_one(pool)
            .await?;
    let mut soul: Soul = snapshot.soul;
    for change in changes {
        if let HomeChange::EditSoul { field, after, .. } = change {
            *soul.field_mut(&field) = after;
        }
    }
    for text in [&soul.persona, &soul.nickname, &soul.examples] {
        crate::moderation::check_text(text)?;
    }
    update_character_with_resources_in_pool(
        pool,
        &try_app_data_dir()?,
        UpdateCharacterRequest {
            id: character_id.into(),
            name: snapshot.name,
            persona: soul.persona,
            user_nickname: soul.nickname,
            source_format,
            updated_at: chrono::Utc::now().timestamp_millis(),
            description: None,
            avatar_path: None,
            greeting: None,
            example_dialogue: Some(soul.examples),
            runtime_profile_json: None,
            user_modified_at: None,
        },
    )
    .await
}
