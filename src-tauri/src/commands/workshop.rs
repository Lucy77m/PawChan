// pattern: Imperative Shell
use crate::error::KokoroError;
use crate::ipc::events::WorkshopUpdated;
use crate::ipc::wire::emit;
use crate::markdown_memory::CompanionHome;
use crate::vision::server::VisionServer;
use crate::workshop::feeding::{self, FeedingKind, FeedingOffer, FeedingText};
use crate::workshop::shelf::{ObjectKind, WorkshopMoment, WorkshopObject};
use crate::workshop::Workshop;
use chrono::Local;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tokio::sync::Mutex;

/// Old books are only mentioned to someone who is at the keyboard.
const PRESENT_IDLE_SECS: i64 = 180;

/// These commands read a path the person dropped, so only the pet window may call them.
fn require_pet(window: &WebviewWindow) -> Result<(), KokoroError> {
    if window.label() == "pet" {
        Ok(())
    } else {
        Err(KokoroError::Unauthorized(
            "Only the pet window can be fed".to_string(),
        ))
    }
}

fn record(app: &AppHandle, kind: ObjectKind, name: &str) {
    if let Some(workshop) = app.try_state::<Workshop>() {
        workshop.record_fed(kind, name, Local::now());
        let _ = emit(app, WorkshopUpdated);
    }
}

#[tauri::command]
#[specta::specta]
pub async fn inspect_feeding(
    window: WebviewWindow,
    path: String,
) -> Result<FeedingOffer, KokoroError> {
    require_pet(&window)?;
    Ok(feeding::offer(&PathBuf::from(path)))
}

#[tauri::command]
#[specta::specta]
pub async fn read_feeding_text(
    window: WebviewWindow,
    app: AppHandle,
    path: String,
) -> Result<FeedingText, KokoroError> {
    require_pet(&window)?;
    let text = feeding::read_text(&PathBuf::from(path)).map_err(KokoroError::Validation)?;
    record(&app, ObjectKind::Book, &text.name);
    Ok(text)
}

#[tauri::command]
#[specta::specta]
pub async fn upload_feeding_image(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<Mutex<VisionServer>>>,
    path: String,
) -> Result<String, KokoroError> {
    require_pet(&window)?;
    let _upload = crate::ipc::admit_operation(&app, "vision", "local-upload")?;
    let path = PathBuf::from(path);
    let bytes = feeding::read_bounded(&path, FeedingKind::Image, feeding::MAX_IMAGE_BYTES)
        .map_err(KokoroError::Validation)?;
    crate::moderation::check_image(&bytes).await?;
    let name = feeding::offer(&path).name;
    let url = state
        .lock()
        .await
        .upload(&bytes, &name)
        .map_err(KokoroError::ExternalService)?;
    record(&app, ObjectKind::Keepsake, &name);
    Ok(url)
}

#[tauri::command]
#[specta::specta]
pub async fn list_workshop_objects(
    workshop: State<'_, Workshop>,
) -> Result<Vec<WorkshopObject>, KokoroError> {
    Ok(workshop.objects())
}

/// Takes a book off the shelf. No file on disk is involved.
#[tauri::command]
#[specta::specta]
pub async fn remove_workshop_object(
    app: AppHandle,
    workshop: State<'_, Workshop>,
    id: String,
) -> Result<(), KokoroError> {
    if workshop.remove(&id) {
        let _ = emit(&app, WorkshopUpdated);
    }
    Ok(())
}

/// A dream or an old book worth mentioning now, or nothing.
#[tauri::command]
#[specta::specta]
pub async fn take_workshop_moment(
    workshop: State<'_, Workshop>,
    home: State<'_, CompanionHome>,
) -> Result<Option<WorkshopMoment>, KokoroError> {
    let away =
        crate::harness::presence::idle_seconds().is_some_and(|idle| idle >= PRESENT_IDLE_SECS);
    if away || !home.config().journal_enabled {
        return Ok(None);
    }
    Ok(workshop.take_moment(Local::now()))
}
