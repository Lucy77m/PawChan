// pattern: Imperative Shell
//! IPC and the `langcore://` part-image protocol for the local LangCore library.
use crate::error::KokoroError;
use crate::ipc::{admit_operation, events::LangcoreBindingUpdated, wire::emit};
use crate::langcore::{self, LangcoreModelInfo, LangcoreRig};
use crate::utils::paths::try_app_data_dir;
use std::path::PathBuf;
use tauri::{http, AppHandle};

async fn run<T: Send + 'static>(
    app: &AppHandle,
    name: &'static str,
    task: impl FnOnce(PathBuf) -> Result<T, KokoroError> + Send + 'static,
) -> Result<T, KokoroError> {
    let work = admit_operation(app, "langcore-library", name)?;
    tokio::task::spawn_blocking(move || {
        let _work = work;
        task(try_app_data_dir()?)
    })
    .await
    .map_err(|error| KokoroError::Internal(error.to_string()))?
}

#[tauri::command]
#[specta::specta]
pub async fn list_langcore_models(app: AppHandle) -> Result<Vec<LangcoreModelInfo>, KokoroError> {
    run(&app, "list", |root| langcore::list_models(&root)).await
}

#[tauri::command]
#[specta::specta]
pub async fn get_langcore_rig(
    app: AppHandle,
    model_id: String,
) -> Result<LangcoreRig, KokoroError> {
    run(&app, "read", move |root| {
        langcore::read_rig(&root, &model_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_langcore_model(app: AppHandle, model_id: String) -> Result<(), KokoroError> {
    run(&app, "delete", move |root| {
        langcore::delete_model(&root, &model_id)
    })
    .await?;
    // Every window re-reads its own binding, so one broadcast covers all characters.
    let _ = emit(&app, LangcoreBindingUpdated(String::new()));
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn get_langcore_binding(
    app: AppHandle,
    character_id: String,
) -> Result<Option<String>, KokoroError> {
    run(&app, "binding", move |root| {
        Ok(langcore::binding(&root, &character_id))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn set_langcore_binding(
    app: AppHandle,
    character_id: String,
    model_id: Option<String>,
) -> Result<(), KokoroError> {
    let character = character_id.clone();
    run(&app, "bind", move |root| {
        langcore::set_binding(&root, &character, model_id.as_deref())
    })
    .await?;
    let _ = emit(&app, LangcoreBindingUpdated(character_id));
    Ok(())
}

/// `langcore://localhost/<model id>/<part file>`; the slash arrives percent-encoded.
pub(crate) fn serve_part(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let allowed =
        crate::distribution::allows_avatar_request(context.webview_label(), request.method());
    let admission = admit_operation(context.app_handle(), "langcore-library", "part");
    tauri::async_runtime::spawn_blocking(move || {
        let path = request
            .uri()
            .path()
            .trim_start_matches('/')
            .replace("%2F", "/")
            .replace("%2f", "/");
        let response = http::Response::builder()
            .header("Access-Control-Allow-Origin", "*")
            .header("Cache-Control", "no-store");
        let reply = match (admission, path.split_once('/')) {
            (Ok(_work), Some((id, file))) if allowed && request.method() == http::Method::GET => {
                match try_app_data_dir().and_then(|root| langcore::read_part(&root, id, file)) {
                    Ok(bytes) => response.header("Content-Type", "image/png").body(bytes),
                    Err(_) => response.status(404).body(Vec::new()),
                }
            }
            _ => response.status(403).body(Vec::new()),
        };
        responder.respond(reply.expect("static LangCore response headers"));
    });
}
