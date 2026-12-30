use std::cell::Cell;
use std::time::{Duration, Instant};
use tauri::{Manager, WebviewWindow};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    },
    ProcessFailedEventHandler,
};

/// Restores one window after its page or the shared GPU process dies. Call once per created window.
pub fn watch(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    if let Err(error) = window.with_webview(move |view| {
        let last_reload = Cell::new(None::<Instant>);
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = Default::default();
            // WebView2 supplies the event arguments on its UI thread.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            tracing::warn!(target: "webview", window = %label, kind = kind.0, "WebView2 process failure");
            let Some(window) = app.get_webview_window(&label) else {
                return Ok(());
            };
            let result = match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => {
                    window.eval("window.dispatchEvent(new Event('kokoro:gpu-reset'))")
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                    if last_reload
                        .get()
                        .is_some_and(|last| last.elapsed() < Duration::from_secs(30))
                    {
                        return Ok(());
                    }
                    last_reload.set(Some(Instant::now()));
                    window.reload()
                }
                _ => return Ok(()),
            };
            if let Err(error) = result {
                tracing::error!(target: "webview", window = %label, %error, "Failed to recover WebView2");
            }
            Ok(())
        }));
        // The registration belongs to this WebView, including across page reloads.
        let mut token = 0;
        let result = unsafe {
            view.controller()
                .CoreWebView2()
                .and_then(|core| core.add_ProcessFailed(&handler, &mut token))
        };
        if let Err(error) = result {
            tracing::warn!(target: "webview", %error, "Could not monitor process failures");
        }
    }) {
        tracing::warn!(target: "webview", %error, "Could not access WebView2");
    }
}
