//! The desktop's native evaluation for the app debug tools (`#app-debug` n5, decision D10).
//!
//! The release CSP keeps `script-src 'self'` with no `unsafe-eval`, so an approved script cannot be
//! compiled by the page. Tauri's `WebviewWindow::eval_with_callback` runs outside that policy: this
//! adapter uses it only to hand the approved script, as an async function, to the page's
//! `runApproved` (n3) under the `RunApprovedEval` request id. The page refuses any id that is not an
//! approved, pending run, awaits the function, and answers the settled value itself. The callback
//! reports only whether that hand-over started; a synchronous throw comes back as a value.
//!
//! Feature doc: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md.

use tauri::{AppHandle, Manager};
use tddy_app_debug::AppDebugNativeEvaluator;

use crate::MAIN_WINDOW_LABEL;

/// The page's hook the wrapper calls (installed by `tddy-client-web` while a window is attached).
pub const PAGE_HOOK: &str = "window.__tddyAppDebug";

/// Starts approved scripts in the dashboard window `main`.
pub struct TauriNativeEvaluator {
    app: AppHandle,
}

impl TauriNativeEvaluator {
    #[must_use]
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

/// The JavaScript the webview evaluates for the run `run_request_id`: the script inside an async
/// arrow function handed to the page hook's `runApproved`, the request id as a JSON string, and the
/// whole wrapped so a synchronous throw (a missing hook, a syntax error) is returned as
/// `{ "error": … }` rather than lost.
/// The run id as a JSON string literal. Infallible for a `&str`: there is no string it cannot
/// serialize.
fn json_string(run_request_id: &str) -> String {
    serde_json::to_string(run_request_id)
        .expect("a string is always serializable to a JSON string literal")
}

#[must_use]
pub fn wrapper_script(run_request_id: &str, script: &str) -> String {
    format!(
        "(() => {{\n  try {{\n    {PAGE_HOOK}.runApproved({}, async () => {{\n{script}\n    }});\n  \
         }} catch (e) {{ return {{ error: String(e) }}; }}\n}})()",
        json_string(run_request_id)
    )
}

impl AppDebugNativeEvaluator for TauriNativeEvaluator {
    fn start(&self, run_request_id: &str, script: &str) -> Result<(), String> {
        let Some(window) = self.app.get_webview_window(MAIN_WINDOW_LABEL) else {
            return Err("the dashboard window `main` does not exist".to_string());
        };
        window
            .eval_with_callback(wrapper_script(run_request_id, script), |returned| {
                // The hand-over's own outcome: `{"error":…}` is the wrapper's catch, everything
                // else the hook's acknowledgement. The script's real outcome is answered by the
                // page over the daemon's request path, never here.
                log::debug!(
                    "[tddy-desktop] the native evaluation starting an approved app debug script \
                     returned {returned}"
                );
            })
            .map_err(|error| format!("the webview could not evaluate the wrapper: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wrapper_hands_the_script_to_run_approved_as_an_async_function() {
        // Given an approved script that awaits
        let script = "await new Promise((r) => setTimeout(r, 1)); return document.title;";

        // When it is wrapped for the run `run-7`
        let wrapped = wrapper_script("run-7", script);

        // Then the page hook's runApproved receives the run id and the script as an async function
        assert!(
            wrapped.contains(&format!(
                "{PAGE_HOOK}.runApproved(\"run-7\", async () => {{"
            )),
            "{wrapped}"
        );
        assert!(wrapped.contains(script), "{wrapped}");
    }

    #[test]
    fn the_wrapper_returns_a_thrown_error_as_a_value() {
        // Given any script
        // When it is wrapped
        let wrapped = wrapper_script("run-1", "return 1;");

        // Then a synchronous throw is caught and returned as an error value, never lost
        assert!(wrapped.contains("try {"), "{wrapped}");
        assert!(
            wrapped.contains("catch (e) { return { error: String(e) }; }"),
            "{wrapped}"
        );
    }

    #[test]
    fn a_run_id_is_embedded_as_a_json_string() {
        // Given a run id carrying a quote
        // When it is wrapped
        let wrapped = wrapper_script("run\"); alert(1); (\"", "return 1;");

        // Then the id is JSON-escaped, so it cannot close the call
        assert!(
            wrapped.contains(r#"runApproved("run\"); alert(1); (\"", async"#),
            "{wrapped}"
        );
    }
}
