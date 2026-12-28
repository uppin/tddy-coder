#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_dir::create_session_dir_with_id_on;
    use std::fs;

    const PROC_ID: &str = "019d357e-48ee-7c11-bd44-a967873f58b2";
    const AGENT_ID: &str = "00000000-0000-7000-8000-000000000099";

    #[test]
    fn materialize_unified_session_directory_matches_cli_sessions_subtree() {
        // Given
        let base =
            std::env::temp_dir().join(format!("tddy-slc-materialize-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        // When
        let got = materialize_unified_session_directory(&tddy_fs_testing::DiskFs, &base, PROC_ID)
            .expect("materialize");
        let expected = create_session_dir_with_id_on(&tddy_fs_testing::DiskFs, &base, PROC_ID)
            .expect("with_id");

        // Then
        assert_eq!(
            got, expected,
            "unified materialization must match create_session_dir_with_id (sessions/{{id}})"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_effective_session_id_keeps_process_id_when_backend_differs() {
        // When
        let got = resolve_effective_session_id(Some(PROC_ID), Some(AGENT_ID));

        // Then
        assert_eq!(
            got.as_deref(),
            Some(PROC_ID),
            "process session_id must not be replaced by backend agent session_id"
        );
    }

    #[test]
    fn unified_tree_bootstrap_matches_unified_path() {
        // Given
        let base =
            std::env::temp_dir().join(format!("tddy-slc-unified-tree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let bootstrap = UnifiedSessionTreeBootstrap {
            fs: tddy_fs_testing::disk_fs(),
        };

        // When
        let got = bootstrap
            .ensure_session_directory(&base, PROC_ID)
            .expect("ensure");
        let expected = unified_session_dir_path(&base, PROC_ID);

        // Then
        assert_eq!(
            got, expected,
            "bootstrap must resolve to unified_session_dir_path"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn validate_session_id_segment_rejects_traversal_and_separators() {
        // When / Then
        assert_eq!(
            validate_session_id_segment("..").unwrap_err(),
            SessionIdValidationError::InvalidDot
        );
        assert_eq!(
            validate_session_id_segment("a/b").unwrap_err(),
            SessionIdValidationError::NotSingleSegment
        );
        assert_eq!(
            validate_session_id_segment("").unwrap_err(),
            SessionIdValidationError::Empty
        );
        assert!(validate_session_id_segment("abc-def_012").is_ok());
    }
}
