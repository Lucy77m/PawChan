// pattern: Imperative Shell
//! Optional company on the same screen: up to two more characters, each in a small window of its
//! own. A guest only stands there; chat, speech and harness status stay with the main pet.

use crate::ai::context::AIOrchestrator;
use crate::commands::characters::list_characters_from_pool;
use crate::error::KokoroError;
use crate::utils::paths::try_app_data_dir;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, WebviewWindow};

const MAX_GUESTS: usize = 2;
const LABEL_PREFIX: &str = "guest-";
const WIDTH: f64 = 260.0;
const HEIGHT: f64 = 420.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct GuestPet {
    pub character_id: String,
    pub name: String,
    pub vrm_model: Option<String>,
    pub langcore_model: Option<String>,
}

static GUESTS: Mutex<Option<HashMap<String, GuestPet>>> = Mutex::new(None);

fn guests<T>(use_map: impl FnOnce(&mut HashMap<String, GuestPet>) -> T) -> T {
    let mut slot = GUESTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    use_map(slot.get_or_insert_with(HashMap::new))
}

fn vrm_of(runtime_profile_json: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(runtime_profile_json)
        .ok()?
        .get("vrm_model")?
        .as_str()
        .filter(|model| !model.is_empty())
        .map(str::to_string)
}

/// Characters that have a model a guest window can draw.
async fn drawable(ai: &AIOrchestrator) -> Result<Vec<GuestPet>, KokoroError> {
    let app_data = try_app_data_dir()?;
    Ok(list_characters_from_pool(&ai.db)
        .await?
        .into_iter()
        .filter_map(|character| {
            let vrm_model = vrm_of(&character.runtime_profile_json);
            let langcore_model = crate::langcore::binding(&app_data, &character.id);
            (vrm_model.is_some() || langcore_model.is_some()).then_some(GuestPet {
                character_id: character.id,
                name: character.name,
                vrm_model,
                langcore_model,
            })
        })
        .collect())
}

#[tauri::command]
#[specta::specta]
pub async fn list_guest_candidates(
    ai: State<'_, AIOrchestrator>,
) -> Result<Vec<GuestPet>, KokoroError> {
    let active = ai.get_character_id().await;
    let mut list = drawable(&ai).await?;
    list.retain(|guest| guest.character_id != active);
    Ok(list)
}

#[tauri::command]
#[specta::specta]
pub async fn open_guest_pet(
    app: AppHandle,
    ai: State<'_, AIOrchestrator>,
    character_id: String,
) -> Result<(), KokoroError> {
    let guest = drawable(&ai)
        .await?
        .into_iter()
        .find(|guest| guest.character_id == character_id)
        .ok_or_else(|| KokoroError::NotFound("This character has no model to show".to_string()))?;
    let open = app.webview_windows();
    let label = guests(|map| {
        map.retain(|label, _| open.contains_key(label));
        if let Some((label, _)) = map.iter().find(|(_, g)| g.character_id == character_id) {
            return Ok(label.clone());
        }
        let label = (0..MAX_GUESTS)
            .map(|index| format!("{LABEL_PREFIX}{index}"))
            .find(|label| !map.contains_key(label) && !open.contains_key(label))
            .ok_or_else(|| {
                KokoroError::Validation(format!("At most {MAX_GUESTS} guests fit on the screen"))
            })?;
        map.insert(label.clone(), guest);
        Ok::<_, KokoroError>(label)
    })?;
    if let Some(window) = open.get(&label) {
        return window
            .show()
            .map_err(|error| KokoroError::Internal(error.to_string()));
    }
    let url = if cfg!(debug_assertions) {
        tauri::WebviewUrl::External(
            "http://localhost:1420/src/windows/pet.html"
                .parse()
                .map_err(|_| KokoroError::Internal("Invalid development URL".to_string()))?,
        )
    } else {
        tauri::WebviewUrl::App("src/windows/pet.html".into())
    };
    let _window = tauri::WebviewWindowBuilder::new(&app, &label, url)
        .title("PawChan Guest")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .build()
        .map_err(|error| KokoroError::Internal(error.to_string()))?;
    #[cfg(windows)]
    crate::webview_recovery::watch(&_window);
    Ok(())
}

/// The character a guest window should draw.
#[tauri::command]
#[specta::specta]
pub async fn get_guest_pet(window: WebviewWindow) -> Result<Option<GuestPet>, KokoroError> {
    Ok(guests(|map| map.get(window.label()).cloned()))
}

#[tauri::command]
#[specta::specta]
pub async fn close_guest_pet(window: WebviewWindow) -> Result<(), KokoroError> {
    if !window.label().starts_with(LABEL_PREFIX) {
        return Err(KokoroError::Validation(
            "Only a guest can leave".to_string(),
        ));
    }
    guests(|map| map.remove(window.label()));
    window
        .close()
        .map_err(|error| KokoroError::Internal(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_vrm_model_out_of_a_runtime_profile() {
        assert_eq!(vrm_of(r#"{"vrm_model":"abc"}"#).as_deref(), Some("abc"));
        assert_eq!(vrm_of(r#"{"vrm_model":null}"#), None);
        assert_eq!(vrm_of(""), None);
    }
}
