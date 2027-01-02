//! Script evaluation in the Tddy Desktop webview (`#app-debug` n5, decision D10).
//!
//! The desktop's release CSP (`script-src 'self'`, no `unsafe-eval`) blocks in-page evaluation, so for
//! a window attested as [`Target::Desktop`] the approved script is started by the host's native
//! webview evaluation instead — which the page CSP does not govern. The native call only *starts*
//! the script inside the page's `runApproved` (n3) under the `RunApprovedEval` request id; the page
//! answers the settled value over n2's path exactly as a browser tab does.
//!
//! Feature doc: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md.

use tddy_app_debug_api::api::window::Target;

/// The host application's native webview evaluation, handed to the embedded daemon by Tddy Desktop.
pub trait AppDebugNativeEvaluator: Send + Sync {
    /// Start `script` in the dashboard window as the approved run `run_request_id`. `Err` when the
    /// window could not evaluate at all; the script's own outcome arrives as the page's answer.
    fn start(&self, run_request_id: &str, script: &str) -> Result<(), String>;
}

/// Where an approved script runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalSite {
    /// The browser tab runs it itself, on `RunApprovedEval`.
    InPage,
    /// The host's native evaluation starts it inside the page.
    Native,
    /// A desktop window on a daemon without a native evaluator: refused, never run in-page.
    Unavailable,
}

/// The site for a window of `target`, given whether this daemon holds a native evaluator.
#[must_use]
pub fn eval_site(target: Target, has_native_evaluator: bool) -> EvalSite {
    match target {
        Target::Browser => EvalSite::InPage,
        Target::Desktop if has_native_evaluator => EvalSite::Native,
        Target::Desktop => EvalSite::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_target_routes_eval_to_the_native_evaluator() {
        // Given a desktop window on a daemon whose host provided a native evaluator
        // When the eval site is chosen
        // Then the native evaluation starts the script
        assert_eq!(eval_site(Target::Desktop, true), EvalSite::Native);
    }

    #[test]
    fn a_browser_tab_runs_its_approved_script_itself_whatever_the_host() {
        // Given a browser tab, on a daemon with and without a native evaluator
        // When the eval site is chosen
        // Then the page runs it in both cases
        assert_eq!(
            [
                eval_site(Target::Browser, true),
                eval_site(Target::Browser, false)
            ],
            [EvalSite::InPage, EvalSite::InPage]
        );
    }

    #[test]
    fn a_desktop_window_without_a_native_evaluator_is_never_sent_an_in_page_run() {
        // Given a desktop window on a daemon with no native evaluator
        // When the eval site is chosen
        // Then it is unavailable — the page's CSP would block it, and it is never tried
        assert_eq!(eval_site(Target::Desktop, false), EvalSite::Unavailable);
    }
}
