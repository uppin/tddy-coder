//! Creating a session directory under a tddy data directory: the unified layout
//! `{base}/sessions/{id}/`, through the filesystem port.
//!
//! The creators are the `:api`'s store (`tddy_changeset_api::api::store`) — the session
//! directory's disk reaches are the store's surface, which the deep callers name through the
//! interface. This module re-exports them at the old path and keeps their tests. The layout
//! constants are the session store's interface ([`tddy_session_store_api::api::output`]).

pub use tddy_changeset_api::api::store::{
    create_session_dir_in_on, create_session_dir_under_on, create_session_dir_with_id_on,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_session_dir_in_uses_explicit_base_not_repo_path() {
        let sessions_home =
            std::env::temp_dir().join(format!("tddy-core-sessions-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sessions_home);
        let repo =
            std::env::temp_dir().join(format!("tddy-plan-artifact-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let got = create_session_dir_in_on(&tddy_fs_testing::DiskFs, &sessions_home).unwrap();
        assert!(
            !got.starts_with(&repo),
            "session dir must not be derived from repo path"
        );
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&sessions_home);
    }
}
