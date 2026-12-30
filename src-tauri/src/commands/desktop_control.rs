// pattern: Imperative Shell
use crate::desktop_control::DesktopConfirmation;
use crate::error::KokoroError;

/// Desktop operations waiting for a click. Answered through the chat tool approval commands.
#[tauri::command]
#[specta::specta]
pub async fn list_desktop_confirmations() -> Result<Vec<DesktopConfirmation>, KokoroError> {
    Ok(crate::desktop_control::waiting())
}
