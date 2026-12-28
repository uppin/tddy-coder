//! Session directories and shared path helpers (goal-agnostic).
//! Structured JSON parsing and TDD artifact writers live in `tddy-workflow-recipes`.

mod writer;

// The path layout is the interface's: re-exported here so `tddy_session_store::output::…` — and
// through `tddy-core`, `tddy_core::output::…` — keeps naming it. The session-directory creators
// live in `tddy-changeset` now; `tddy-core` re-exports them from there.
pub use tddy_session_store_api::api::output::{
    default_tddy_data_dir, default_tddy_data_dir_for, plan_artifacts_root, slugify_directory_name,
    SESSIONS_SUBDIR,
};
pub use writer::{
    inject_cross_references_on, read_impl_session_file_on, read_session_file_on,
    write_impl_session_file_on, write_session_file_on,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_tddy_data_dir_debug_is_tmp_tddy() {
        assert_eq!(
            default_tddy_data_dir_for(true),
            Some(std::path::PathBuf::from("tmp").join(".tddy"))
        );
    }

    #[test]
    fn default_tddy_data_dir_release_is_none() {
        assert_eq!(default_tddy_data_dir_for(false), None);
    }

    #[test]
    fn plan_artifacts_root_is_under_session_dir() {
        let root = std::env::temp_dir().join(format!(
            "tddy-plan-artifact-sessions-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let sessions = root.join("sessions");
        let sid = sessions.join("a97addd3-c31b-442b-a6b0-a63abe99e11d");
        std::fs::create_dir_all(&sid).unwrap();
        assert_eq!(plan_artifacts_root(&sid), sid.join("artifacts"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
