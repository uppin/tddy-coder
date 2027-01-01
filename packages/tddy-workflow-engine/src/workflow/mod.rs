//! Workflow state machine for tddy-coder.

pub mod ids;
pub mod recipe;

use crate::backend::RemoteToolEnv;
use std::collections::HashMap;

/// Extract a [`RemoteToolEnv`] from a context map.
///
/// Returns `Some(RemoteToolEnv)` when `remote_daemon_url`, `remote_session_id`, and
/// `remote_session_token` are all present. Returns `None` when any required key is absent
/// (including the partial-config case).
///
/// Optional keys (`remote_daemon_instance_id`, `remote_livekit_url`, `remote_livekit_room`,
/// `remote_server_identity`, `remote_livekit_token`) are captured when present.
pub fn extract_remote_env_from_ctx(ctx: &HashMap<String, String>) -> Option<RemoteToolEnv> {
    let daemon_url = ctx.get("remote_daemon_url")?.clone();
    let session_id = ctx.get("remote_session_id")?.clone();
    let session_token = ctx.get("remote_session_token")?.clone();
    Some(RemoteToolEnv {
        daemon_url,
        daemon_socket: ctx.get("remote_daemon_socket").cloned(),
        session_id,
        session_token,
        daemon_instance_id: ctx.get("remote_daemon_instance_id").cloned(),
        livekit_url: ctx.get("remote_livekit_url").cloned(),
        livekit_room: ctx.get("remote_livekit_room").cloned(),
        server_identity: ctx.get("remote_server_identity").cloned(),
        livekit_token: ctx.get("remote_livekit_token").cloned(),
    })
}

pub mod action_cache;

mod agent_output;

pub use agent_output::{
    clear_sinks, get_agent_sink, get_progress_sink, set_agent_sink, set_progress_sink, set_sinks,
};

mod file_session_storage;
mod flow_runner;

// Re-export shims: the values and ports live in `tddy-graph`, the runner and the file storage in
// this crate; these modules expose the same paths.
pub mod context {
    pub use tddy_graph::context::*;
}
pub mod graph {
    pub use tddy_graph::graph::*;
}
pub mod hooks {
    pub use tddy_graph::hooks::*;
}
pub mod runner {
    pub use crate::workflow::flow_runner::FlowRunner;
}
pub mod session {
    pub use crate::workflow::file_session_storage::FileSessionStorage;
    pub use tddy_graph::session::*;
}
pub mod task {
    pub use crate::workflow::backend_invoke_task::BackendInvokeTask;
    pub use tddy_graph::task::*;
}
pub mod backend_invoke_task;

mod context_header;
pub mod controller;
pub mod engine;
pub mod engines;
pub mod goal_conditions;
pub mod orchestration;
mod session_continue;
pub(crate) mod session_dir_relocation;

pub use session_continue::start_goal_for_session_continue;

use std::path::PathBuf;

// Removed: Workflow struct, WorkflowState, and all goal methods (plan, acceptance_tests, red, etc.).
// Execution now uses WorkflowEngine + FlowRunner.

/// Options for invoking any workflow goal (backend-agnostic). Recipes map goal ids to behavior;
/// callers pass the same struct for every step.
#[derive(Debug)]
pub struct GoalOptions {
    pub model: Option<String>,
    pub agent_output: bool,
    pub agent_output_sink: Option<crate::backend::AgentOutputSink>,
    pub conversation_output_path: Option<PathBuf>,
    pub inherit_stdin: bool,
    pub allowed_tools_extras: Option<Vec<String>>,
    pub debug: bool,
}

impl Default for GoalOptions {
    fn default() -> Self {
        Self {
            model: None,
            agent_output: false,
            agent_output_sink: None,
            conversation_output_path: None,
            inherit_stdin: true,
            allowed_tools_extras: None,
            debug: false,
        }
    }
}

// ── Session directory relocation helpers (R1, R2, R4) ───────────────────────

pub use crate::workflow::session_dir_relocation::find_git_root;

pub use crate::workflow::context_header::{build_context_header_on, prepend_context_header};

#[cfg(test)]
mod relocation_tests {

    use crate::workflow::session_dir_relocation::find_git_root;
    use crate::workflow::session_dir_relocation::relocate_session_dir;
    use std::fs;
    use tddy_testing_commons::temp_session_dir;

    // ── R4: valid suggestion moves directory ─────────────────────────────────

    #[test]
    fn relocate_moves_session_dir_to_the_suggested_path() {
        // Given
        let root = temp_session_dir("relocate-valid");
        fs::create_dir_all(root.join(".git")).unwrap();
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "docs/plans/",
            dir_name,
            &output_dir,
        )
        .expect("valid suggestion should succeed");

        // Then
        let expected = root.join("docs/plans").join(dir_name);
        assert_eq!(
            result, expected,
            "final path should be at suggested location"
        );
        assert!(expected.exists(), "target directory should exist");
        assert!(
            expected.join("SessionDoc.md").exists(),
            "SessionDoc.md should be present at target"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: absolute-path suggestion falls back silently ──────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_is_an_absolute_path() {
        // Given
        let root = temp_session_dir("relocate-absolute");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "/tmp/evil",
            dir_name,
            &output_dir,
        )
        .expect("absolute path should fall back, not error");

        // Then
        assert_eq!(result, staging, "should fall back to staging path");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: path traversal (dotdot) rejected ─────────────────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_contains_dotdot() {
        // Given
        let root = temp_session_dir("relocate-dotdot");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "../../outside",
            dir_name,
            &output_dir,
        )
        .expect("dotdot path should fall back, not error");

        // Then
        assert_eq!(result, staging, "dotdot path should fall back to staging");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: empty / whitespace suggestion falls back ──────────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_is_whitespace() {
        // Given
        let root = temp_session_dir("relocate-empty");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "   ",
            dir_name,
            &output_dir,
        )
        .expect("whitespace suggestion should fall back, not error");

        // Then
        assert_eq!(
            result, staging,
            "whitespace-only suggestion should fall back"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: suggestion resolves to same path → no-op ──────────────────────────

    #[test]
    fn relocate_returns_staging_unchanged_when_suggestion_resolves_to_same_path() {
        // Given — no .git here → find_git_root falls back to output_dir.parent() == root.
        // Suggestion "output/" → root / "output" / dir_name == staging → noop.
        let root = temp_session_dir("relocate-same");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "output/",
            dir_name,
            &output_dir,
        )
        .expect("same-path suggestion should be a noop, not error");

        // Then
        assert_eq!(result, staging, "same-path should return staging unchanged");
        assert!(
            staging.is_dir(),
            "staging directory should still exist as a real dir"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R2: find_git_root locates .git ancestor ───────────────────────────────

    #[test]
    fn find_git_root_returns_the_ancestor_containing_dot_git() {
        // Given
        let root = temp_session_dir("git-root-find");
        fs::create_dir_all(root.join(".git")).unwrap();
        let nested = root.join("a/b/c");
        fs::create_dir_all(&nested).unwrap();

        // When
        let found = find_git_root(&nested);

        // Then
        assert_eq!(found, root, "should return the ancestor that contains .git");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R2: find_git_root falls back to parent when no .git found ─────────────

    #[test]
    fn find_git_root_falls_back_to_a_parent_directory_when_no_dot_git_exists() {
        // Given — `root` has no .git; temp dirs on supported platforms are outside any
        // git repo, so walking up from `nested` will not find one.
        let root = temp_session_dir("git-root-fallback");
        let nested = root.join("a");
        fs::create_dir_all(&nested).unwrap();

        // When
        let found = find_git_root(&nested);

        // Then — must not return `nested` itself; always walks at least one level up.
        assert_ne!(found, nested, "must not return the input directory itself");
        assert!(found.is_absolute(), "result must be an absolute path");
        assert!(found.is_dir(), "result must be an existing directory");
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod context_header_tests {

    use crate::workflow::context_header::build_context_header_on;
    use crate::workflow::context_header::prepend_context_header;
    use std::fs;
    use tddy_testing_commons::temp_session_dir;

    /// Test-only basenames (production passes manifest-derived basenames from the workflow-recipes layer).
    const CTX_TEST_PRIMARY_DOC: &[&str] = &["SessionDoc.md"];
    const CTX_TEST_PRIMARY_DOC_AND_AT: &[&str] = &["SessionDoc.md", "acceptance-tests.md"];
    const CTX_TEST_REFACTOR: &[&str] = &["refactoring-plan.md"];

    // ── AC1: header lists existing .md files ─────────────────────────────────

    #[test]
    fn context_header_lists_existing_md_files() {
        // Given
        let dir = temp_session_dir("lists-existing");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            header.starts_with("**CRITICAL FOR CONTEXT AND SUMMARY**\n"),
            "header must start with the marker line, got: {:?}",
            &header[..header.floor_char_boundary(200)]
        );
        assert!(
            header.contains("SessionDoc.md:"),
            "header must list SessionDoc.md"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC3: missing artifacts are silently omitted ───────────────────────────

    #[test]
    fn context_header_omits_missing_files() {
        // Given — acceptance-tests.md is NOT created
        let dir = temp_session_dir("omits-missing");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC_AND_AT,
        );

        // Then
        assert!(
            header.contains("SessionDoc.md:"),
            "should list SessionDoc.md"
        );
        assert!(
            !header.contains("acceptance-tests.md:"),
            "must not list missing acceptance-tests.md"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC2: empty plan directory → no header ────────────────────────────────

    #[test]
    fn context_header_is_empty_when_no_md_files_exist() {
        // Given — no .md files
        let dir = temp_session_dir("empty-dir");

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            header.is_empty(),
            "header must be empty when no md files exist, got: {:?}",
            header
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC2: None session_dir → no header ────────────────────────────────────

    #[test]
    fn context_header_is_empty_when_session_dir_is_none() {
        // When
        let header =
            build_context_header_on(&tddy_fs_testing::DiskFs, None, None, CTX_TEST_PRIMARY_DOC);

        // Then
        assert!(
            header.is_empty(),
            "header must be empty when session_dir is None"
        );
    }

    // ── AC4: paths are absolute ───────────────────────────────────────────────

    #[test]
    fn context_header_uses_absolute_paths() {
        // Given
        let dir = temp_session_dir("abs-paths");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        let doc_line = header
            .lines()
            .find(|l| l.starts_with("SessionDoc.md:"))
            .expect("header must contain a SessionDoc.md line");
        let path_str = doc_line.trim_start_matches("SessionDoc.md:").trim();
        assert!(
            std::path::Path::new(path_str).is_absolute(),
            "SessionDoc.md path must be absolute, got: {}",
            path_str
        );
        assert!(
            std::path::Path::new(path_str).exists(),
            "listed path must exist on disk: {}",
            path_str
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC6: original prompt appears after header ─────────────────────────────

    #[test]
    fn prepend_places_the_context_header_before_the_prompt() {
        // Given
        let dir = temp_session_dir("prepend-adds");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();
        let original = "Do the task.".to_string();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            original.clone(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            result.starts_with("<context-reminder>"),
            "result must start with context-reminder tag"
        );
        assert!(
            result.contains("**CRITICAL FOR CONTEXT AND SUMMARY**"),
            "result must contain header marker inside context-reminder"
        );
        assert!(
            result.contains("</context-reminder>"),
            "result must contain closing context-reminder tag"
        );
        let close_tag = "</context-reminder>";
        let close_pos = result.find(close_tag).expect("must find closing tag");
        let after_tag = &result[close_pos + close_tag.len()..];
        let body = after_tag.trim_start_matches('\n');
        assert_eq!(
            body, original,
            "original prompt must appear verbatim after the context-reminder block"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── context-reminder tags wrap the header block ────────────────────────────

    #[test]
    fn prepend_wraps_the_header_in_context_reminder_tags() {
        // Given
        let dir = temp_session_dir("wrap-tags");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            "Task.".to_string(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            result.starts_with("<context-reminder>\n"),
            "header block must start with <context-reminder> and newline"
        );
        let inner_start = "<context-reminder>\n".len();
        let inner = &result[inner_start..];
        assert!(
            inner.starts_with("**CRITICAL FOR CONTEXT AND SUMMARY**"),
            "first line inside tags must be the marker"
        );
        assert!(
            result.contains("\n</context-reminder>\n"),
            "closing tag must be followed by newline before prompt body"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC (R9): context header lists refactoring-plan.md when in the basename list ─

    #[test]
    fn context_header_includes_refactoring_plan_when_it_is_in_the_basename_list() {
        // Given
        let dir = temp_session_dir("includes-refactoring-plan");
        fs::write(
            dir.join("refactoring-plan.md"),
            "# Refactoring Plan\n## Tasks\n- Rename",
        )
        .unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_REFACTOR,
        );

        // Then
        assert!(
            header.contains("refactoring-plan.md:"),
            "artifact list must include refactoring-plan.md so it appears in context headers, \
             got header: {:?}",
            header
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC7: no-op when header is empty ──────────────────────────────────────

    #[test]
    fn prepend_returns_the_original_prompt_unchanged_when_no_header_exists() {
        // Given — no .md files → build_context_header returns ""
        let dir = temp_session_dir("prepend-noop");
        let original = "Do the task.".to_string();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            original.clone(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert_eq!(
            result, original,
            "prompt must be unchanged when no header is needed"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
