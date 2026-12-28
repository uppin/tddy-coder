#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn both_orchestrator_roles_are_orchestrator_roles() {
        // When
        let roles = [PROJECT_HOME_ROLE, ORCHESTRATOR_ROLE].map(is_orchestrator_role);

        // Then
        assert_eq!(roles, [true, true]);
    }

    #[test]
    fn an_empty_or_unknown_role_is_not() {
        // When
        let roles =
            ["", "  ", "Orchestrator", "project-home-ish", "reviewer"].map(is_orchestrator_role);

        // Then
        assert_eq!(roles, [false; 5]);
    }

    #[test]
    fn a_session_yaml_without_a_target_reads_none_and_writes_none() {
        // Given a file written before `target` was recorded
        let yaml = "session_id: s1\nproject_id: p1\ncreated_at: \"2026-10-22T00:00:00Z\"\nupdated_at: \"2026-10-22T00:00:00Z\"\nstatus: active\n";

        // When it is read and written back
        let metadata: SessionMetadata = serde_yaml::from_str(yaml).expect("legacy metadata parses");
        let written = serde_yaml::to_string(&metadata).expect("metadata serializes");

        // Then the agent runs on this host, and the record gains no key
        assert_eq!(metadata.target, None);
        assert!(
            !written.contains("target"),
            "a session without a target writes none: {written}"
        );
    }

    #[test]
    fn a_session_on_an_ssh_target_keeps_it_through_a_write_and_a_read() {
        // Given a session whose agent runs on the ssh host `buildbox`
        let dir = tempfile::tempdir().expect("a session directory");
        let metadata = SessionMetadata {
            target: Some(crate::session_target::SessionTarget::ssh("buildbox")),
            ..a_claude_cli_session()
        };

        // When its record is written and read back
        write_session_metadata_on(&tddy_fs_testing::DiskFs, dir.path(), &metadata)
            .expect("the record is written");
        let file = fs::read_to_string(dir.path().join(SESSION_METADATA_FILENAME))
            .expect("the record is on disk");
        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, dir.path())
            .expect("the record reads back");

        // Then the file names the target's kind and host, and the target survives
        assert!(
            file.contains("target:\n  kind: ssh\n  config_host: buildbox\n"),
            "the record spells the target as a map: {file}"
        );
        assert_eq!(
            read.target,
            Some(crate::session_target::SessionTarget::ssh("buildbox"))
        );
    }

    #[test]
    fn a_target_session_records_its_owner_subject() {
        // Given a target session whose start recorded who reached the target
        let dir = tempfile::tempdir().expect("a session directory");
        let metadata = SessionMetadata {
            target: Some(crate::session_target::SessionTarget::ssh("buildbox")),
            owner_subject: Some("ada-on-github".to_string()),
            ..a_claude_cli_session()
        };

        // When its record is written and read back
        write_session_metadata_on(&tddy_fs_testing::DiskFs, dir.path(), &metadata)
            .expect("the record is written");
        let file = fs::read_to_string(dir.path().join(SESSION_METADATA_FILENAME))
            .expect("the record is on disk");
        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, dir.path())
            .expect("the record reads back");

        // Then the owner subject survives, named in the file
        assert!(file.contains("owner_subject: ada-on-github"), "{file}");
        assert_eq!(read.owner_subject.as_deref(), Some("ada-on-github"));
    }

    #[test]
    fn a_session_yaml_without_an_owner_subject_reads_none_and_writes_none() {
        // Given a file written before owner subjects were recorded
        let yaml = "session_id: s1\nproject_id: p1\ncreated_at: \"2026-10-22T00:00:00Z\"\nupdated_at: \"2026-10-22T00:00:00Z\"\nstatus: active\n";

        // When it is read and written back
        let metadata: SessionMetadata = serde_yaml::from_str(yaml).expect("legacy metadata parses");
        let written = serde_yaml::to_string(&metadata).expect("metadata serializes");

        // Then no owner is invented, and the record gains no key
        assert_eq!(metadata.owner_subject, None);
        assert!(!written.contains("owner_subject"), "{written}");
    }

    #[test]
    fn a_session_yaml_without_the_key_reads_as_not_managed() {
        // Given a file written before `managed_codebase` was recorded
        let yaml = "session_id: s1\nproject_id: p1\ncreated_at: \"2026-10-22T00:00:00Z\"\nupdated_at: \"2026-10-22T00:00:00Z\"\nstatus: active\n";

        // When it is read
        let metadata: SessionMetadata = serde_yaml::from_str(yaml).expect("legacy metadata parses");

        // Then the session is not managed
        assert!(!metadata.managed_codebase);
    }

    #[test]
    fn write_initial_tool_session_metadata_uses_dir_basename_as_session_id() {
        let tmp =
            std::env::temp_dir().join(format!("tddy-session-meta-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let sid = "018f1234-5678-7abc-8def-123456789abc";
        let session_dir = tmp.join("sessions").join(sid);
        fs::create_dir_all(&session_dir).unwrap();

        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-1".to_string(),
                repo_path: Some("/repo".to_string()),
                pid: Some(4242),
                tool: Some("tddy-coder".to_string()),
                livekit_room: None,
                previous_session_id: None,
                session_type: None,
                model: None,

                activity_status: None,
                hook_token: None,
                sandbox: None,
                agent: None,
                recipe: None,
            },
        )
        .unwrap();

        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
        assert_eq!(read.session_id, sid);
        assert_eq!(read.project_id, "proj-1");
        assert_eq!(read.status, "active");
        assert_eq!(read.repo_path.as_deref(), Some("/repo"));
        assert_eq!(read.pid, Some(4242));
        assert_eq!(read.tool.as_deref(), Some("tddy-coder"));
        assert!(read.livekit_room.is_none());
        assert!(!read.pending_elicitation);
        assert!(read.previous_session_id.is_none());

        let _ = fs::remove_dir_all(&tmp);
    }

    /// **claude_cli_metadata_round_trip** — `.session.yaml` must preserve `session_type` and
    /// `model` through a write/read cycle.
    #[test]
    fn claude_cli_metadata_round_trip() {
        let tmp = std::env::temp_dir().join(format!(
            "tddy-session-meta-claude-cli-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let sid = "01900000-0000-7000-8000-000000000cli";
        let session_dir = tmp.join("sessions").join(sid);
        fs::create_dir_all(&session_dir).unwrap();

        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-claude".to_string(),
                repo_path: Some("/tmp/worktrees/claude-cli-01900000".to_string()),
                pid: Some(7777),
                tool: None,
                livekit_room: None,
                previous_session_id: None,
                session_type: Some("claude-cli".to_string()), // NEW FIELD — compile error
                model: Some("claude-sonnet-4-6".to_string()), // NEW FIELD — compile error

                activity_status: None,
                hook_token: None,
                sandbox: None,
                agent: None,
                recipe: None,
            },
        )
        .unwrap();

        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
        assert_eq!(
            read.session_type.as_deref(),
            Some("claude-cli"),
            "session_type must survive write/read round-trip"
        );
        assert_eq!(
            read.model.as_deref(),
            Some("claude-sonnet-4-6"),
            "model must survive write/read round-trip"
        );

        // Verify that legacy .session.yaml without session_type/model still deserializes (backward
        // compatibility: both fields must have #[serde(default)]).
        let legacy_yaml = format!(
            r#"session_id: {sid}
project_id: proj-legacy
created_at: "2026-01-01T00:00:00Z"
updated_at: "2026-01-01T00:00:00Z"
status: active
"#
        );
        let legacy: SessionMetadata = serde_yaml::from_str(&legacy_yaml)
            .expect("legacy .session.yaml without session_type/model must deserialize");
        assert!(
            legacy.session_type.is_none(),
            "session_type must default to None for legacy sessions"
        );
        assert!(
            legacy.model.is_none(),
            "model must default to None for legacy sessions"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// A tool session must persist which coding agent and workflow recipe it was started with,
    /// so a later resume can restore them instead of falling back to the default agent (`claude`).
    /// This is the root cause behind a resumed `cursor` / `pr-stack` session silently running as
    /// `claude`: `.session.yaml` never carried the agent/recipe, so resume had nothing to restore.
    #[test]
    fn agent_and_recipe_round_trip_through_session_yaml() {
        // Given a fresh tool session started with the cursor agent on the pr-stack recipe
        let tmp = std::env::temp_dir().join(format!("tddy-agent-recipe-rt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let session_dir = tmp
            .join("sessions")
            .join("019f243a-8e31-7203-81dd-53f5ef8b9352");
        fs::create_dir_all(&session_dir).unwrap();

        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-prstack".to_string(),
                agent: Some("cursor".to_string()),
                recipe: Some("pr-stack".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        // When the metadata is read back (as resume does)
        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();

        // Then both the agent and the recipe survive the round-trip
        assert_eq!(
            read.agent.as_deref(),
            Some("cursor"),
            "agent must survive write/read round-trip so resume restores it"
        );
        assert_eq!(
            read.recipe.as_deref(),
            Some("pr-stack"),
            "recipe must survive write/read round-trip so resume restores it"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// A legacy `.session.yaml` written before agent/recipe were persisted must still deserialize,
    /// with both fields defaulting to `None`.
    #[test]
    fn legacy_session_yaml_without_agent_recipe_defaults_to_none() {
        // Given a legacy metadata file with no agent/recipe keys
        let yaml = r#"session_id: legacy-sess
project_id: proj-legacy
created_at: "2026-01-01T00:00:00Z"
updated_at: "2026-01-01T00:00:00Z"
status: active
"#;

        // When it is deserialized
        let meta: SessionMetadata =
            serde_yaml::from_str(yaml).expect("legacy YAML must deserialise");

        // Then agent and recipe default to None
        assert!(
            meta.agent.is_none(),
            "agent must default to None for legacy sessions"
        );
        assert!(
            meta.recipe.is_none(),
            "recipe must default to None for legacy sessions"
        );
    }

    /// `activity_status` survives a write/read round-trip through `.session.yaml`.
    #[test]
    fn activity_status_round_trips_through_session_yaml() {
        let tmp =
            std::env::temp_dir().join(format!("tddy-activity-status-rt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let session_dir = tmp.join("sessions").join("sess-act-rt");
        fs::create_dir_all(&session_dir).unwrap();

        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-rt".to_string(),
                session_type: Some("claude-cli".to_string()),
                model: Some("claude-sonnet-4-6".to_string()),
                activity_status: Some("Running".to_string()),
                hook_token: None,
                ..Default::default()
            },
        )
        .unwrap();

        let read = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
        assert_eq!(
            read.activity_status.as_deref(),
            Some("Running"),
            "activity_status must survive write/read round-trip"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// `hook_token` is omitted from the YAML when `None` (no key present in file).
    #[test]
    fn hook_token_omitted_when_none() {
        let tmp = std::env::temp_dir().join(format!("tddy-hook-token-none-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let session_dir = tmp.join("sessions").join("sess-ht-none");
        fs::create_dir_all(&session_dir).unwrap();

        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-ht".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let yaml_text =
            std::fs::read_to_string(session_dir.join(SESSION_METADATA_FILENAME)).unwrap();
        assert!(
            !yaml_text.contains("hook_token"),
            "hook_token must not appear in YAML when None; got:\n{yaml_text}"
        );
        assert!(
            !yaml_text.contains("activity_status"),
            "activity_status must not appear in YAML when None; got:\n{yaml_text}"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// Legacy `.session.yaml` without `activity_status` or `hook_token` must still deserialise
    /// (both fields have `#[serde(default)]`).
    #[test]
    fn legacy_session_yaml_without_new_fields_deserializes() {
        let yaml = r#"session_id: old-sess
project_id: proj-legacy
created_at: "2026-01-01T00:00:00Z"
updated_at: "2026-01-01T00:00:00Z"
status: active
"#;
        let meta: SessionMetadata =
            serde_yaml::from_str(yaml).expect("legacy YAML must deserialise");
        assert!(
            meta.activity_status.is_none(),
            "activity_status must default to None"
        );
        assert!(meta.hook_token.is_none(), "hook_token must default to None");
    }

    /// **The disk-full regression.** A rewrite that cannot complete must leave the session
    /// listable: the old `.session.yaml` stays whole rather than becoming the 0-byte file that
    /// makes a running session disappear from the daemon and the web.
    ///
    /// A read-only session directory stands in for the full filesystem — both make the write
    /// impossible, and the point of the fix is that the impossibility lands on a swap file.
    #[cfg(unix)]
    #[test]
    fn failed_metadata_rewrite_leaves_the_session_readable() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = std::env::temp_dir().join(format!("tddy-nospace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let session_dir = tmp.join("sessions").join("sess-nospace");
        fs::create_dir_all(&session_dir).unwrap();
        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-nospace".to_string(),
                activity_status: Some("Running".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        fs::set_permissions(&session_dir, fs::Permissions::from_mode(0o555)).unwrap();
        // root ignores permission bits, leaving nothing for this case to observe.
        let unwritable = std::fs::File::create(session_dir.join(".probe")).is_err();

        let result =
            update_activity_status_on(&tddy_fs_testing::DiskFs, &session_dir, "WaitingForInput");
        let after = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir);
        fs::set_permissions(&session_dir, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&tmp);

        if !unwritable {
            return;
        }
        assert!(
            result.is_err(),
            "a write that cannot complete must report it"
        );
        let after = after.expect("`.session.yaml` must still parse after a failed rewrite");
        assert_eq!(
            after.activity_status.as_deref(),
            Some("Running"),
            "the previous metadata must survive intact, not be half-replaced"
        );
    }

    /// `update_activity_status` must overwrite only `activity_status` and bump `updated_at`;
    /// all other fields (including `status`) must be unchanged.
    #[test]
    fn update_activity_status_overwrites_only_status_and_bumps_updated_at() {
        let tmp = std::env::temp_dir().join(format!("tddy-upd-act-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let session_dir = tmp.join("sessions").join("sess-upd");
        fs::create_dir_all(&session_dir).unwrap();

        let original_updated_at = "2026-06-13T10:00:00Z";
        write_initial_tool_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            InitialToolSessionMetadataOpts {
                project_id: "proj-upd".to_string(),
                session_type: Some("claude-cli".to_string()),
                activity_status: Some("Started".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        // Manually set a known `updated_at` for comparison.
        {
            let mut meta =
                read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
            meta.updated_at = original_updated_at.to_string();
            write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &meta).unwrap();
        }

        update_activity_status_on(&tddy_fs_testing::DiskFs, &session_dir, "WaitingForInput")
            .expect("update_activity_status must succeed");

        let updated = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
        assert_eq!(
            updated.activity_status.as_deref(),
            Some("WaitingForInput"),
            "activity_status must be updated to WaitingForInput"
        );
        assert_eq!(
            updated.status, "active",
            "session status field must remain 'active'"
        );
        assert_ne!(
            updated.updated_at, original_updated_at,
            "updated_at must be bumped by update_activity_status"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// A `.session.yaml` for a `workspace` session with no split placement recorded. Built by
    /// deserialization because [`SessionMetadata`] is `deny_unknown_fields`: a fixture that parses
    /// is one the daemon would also accept off disk.
    fn a_workspace_session() -> SessionMetadata {
        serde_yaml::from_str(
            r#"session_id: 018f1234-5678-7abc-8def-123456789abc
project_id: proj-split
created_at: "2026-05-01T12:00:00Z"
updated_at: "2026-05-01T12:00:00Z"
status: active
session_type: workspace
"#,
        )
        .expect("the fixture must be a .session.yaml SessionMetadata accepts")
    }

    fn a_workspace_session_paired_with(
        agent_daemon_instance_id: Option<&str>,
        agent_session_id: Option<&str>,
    ) -> SessionMetadata {
        SessionMetadata {
            agent_daemon_instance_id: agent_daemon_instance_id.map(str::to_string),
            agent_session_id: agent_session_id.map(str::to_string),
            ssh_config_host: None,
            managed_codebase: false,
            session_role: None,
            ..a_workspace_session()
        }
    }

    #[test]
    fn a_recorded_tmux_session_round_trips_through_session_yaml() {
        // Given
        let session = SessionMetadata {
            tmux_session: Some("tddy-018f1234".to_string()),
            ..a_workspace_session()
        };

        // When
        let yaml = serde_yaml::to_string(&session).unwrap();
        let read: SessionMetadata = serde_yaml::from_str(&yaml).unwrap();

        // Then
        assert_eq!(read.tmux_session.as_deref(), Some("tddy-018f1234"));
    }

    #[test]
    fn a_session_yaml_without_a_tmux_session_reads_none_and_writes_none() {
        // Given a session that records no tmux session
        let session = a_workspace_session();

        // When it is written and read back
        let yaml = serde_yaml::to_string(&session).unwrap();
        let read: SessionMetadata = serde_yaml::from_str(&yaml).unwrap();

        // Then the file carries no `tmux_session` key — the shape of a file written before the
        // field existed — and reading it yields `None`
        assert!(
            !yaml.contains("tmux_session"),
            "an absent tmux session must not be written; got:\n{yaml}"
        );
        assert_eq!(read.tmux_session, None);
    }

    #[test]
    fn a_session_without_a_resume_token_writes_no_resume_token_field() {
        // Given
        let session = a_workspace_session();

        // When
        let yaml = serde_yaml::to_string(&session).unwrap();

        // Then
        assert!(
            !yaml.contains("harness_resume_token"),
            "an absent token must not be written; got:\n{yaml}"
        );
    }

    #[test]
    fn a_recorded_resume_token_round_trips_through_session_yaml() {
        // Given
        let session = SessionMetadata {
            harness_resume_token: Some("tok-123".to_string()),
            ..a_workspace_session()
        };

        // When
        let read_back: SessionMetadata =
            serde_yaml::from_str(&serde_yaml::to_string(&session).unwrap()).unwrap();

        // Then
        assert_eq!(read_back.harness_resume_token.as_deref(), Some("tok-123"));
    }

    #[test]
    fn reads_the_paired_agent_when_both_halves_are_recorded() {
        // Given
        let meta = a_workspace_session_paired_with(Some("daemon-7"), Some("session-9"));

        // When
        let pairing = paired_agent(&meta);

        // Then
        assert_eq!(pairing, Some(("daemon-7", "session-9")));
    }

    /// Half a pairing names a host but nothing on it that works in the checkout, so it is read as
    /// none rather than acted on.
    #[test]
    fn reads_a_pairing_missing_its_session_id_as_no_paired_agent() {
        // Given
        let meta = a_workspace_session_paired_with(Some("daemon-7"), None);

        // When
        let pairing = paired_agent(&meta);

        // Then
        assert_eq!(pairing, None);
    }

    /// A present-but-blank field is the same non-answer as an absent one: it names no session to
    /// route a withdrawal to.
    #[test]
    fn reads_a_blank_session_id_as_no_paired_agent() {
        // Given
        let meta = a_workspace_session_paired_with(Some("daemon-7"), Some("   "));

        // When
        let pairing = paired_agent(&meta);

        // Then
        assert_eq!(pairing, None);
    }

    #[test]
    fn reads_no_paired_agent_for_a_standalone_workspace_session() {
        // Given
        let meta = a_workspace_session();

        // When
        let pairing = paired_agent(&meta);

        // Then
        assert_eq!(pairing, None);
    }

    #[rstest::rstest]
    #[case::a_claude_cli_session("claude-cli")]
    #[case::a_tool_session("tool")]
    #[case::a_cursor_cli_session("cursor-cli")]
    fn an_unconfined_local_agent_reads_host_paths(#[case] session_type: &str) {
        // Given a session whose agent runs on this host with nothing confining it
        let meta = SessionMetadata {
            session_type: Some(session_type.to_string()),
            ..a_workspace_session()
        };

        // When / Then
        assert!(
            reads_host_paths(&meta),
            "{session_type} should read host paths"
        );
    }

    #[rstest::rstest]
    #[case::a_seatbelt_jailed_agent(SessionMetadata { sandbox: Some(true), ..a_claude_cli_session() })]
    #[case::a_managed_codebase_agent(SessionMetadata { managed_codebase: true, ..a_claude_cli_session() })]
    #[case::a_split_or_sandboxed_codebase_agent(SessionMetadata {
        codebase_daemon_instance_id: Some("daemon-7".to_string()),
        codebase_session_id: Some("session-9".to_string()),
        ..a_claude_cli_session()
    })]
    #[case::an_agent_whose_tools_run_over_ssh(SessionMetadata {
        ssh_config_host: Some("buildbox".to_string()),
        ..a_claude_cli_session()
    })]
    #[case::an_agent_that_runs_on_a_target(SessionMetadata {
        target: Some(crate::session_target::SessionTarget::ssh("buildbox")),
        ..a_claude_cli_session()
    })]
    #[case::a_workspace_checkout(a_workspace_session())]
    fn a_confined_or_relocated_agent_does_not_read_host_paths(#[case] meta: SessionMetadata) {
        // Given a session whose agent cannot open an arbitrary path on this host

        // When / Then
        assert!(
            !reads_host_paths(&meta),
            "{meta:?} should not read host paths"
        );
    }

    #[test]
    fn an_explicitly_unsandboxed_agent_reads_host_paths() {
        // Given a session that recorded `sandbox: false` rather than leaving it absent
        let meta = SessionMetadata {
            sandbox: Some(false),
            ..a_claude_cli_session()
        };

        // When / Then
        assert!(reads_host_paths(&meta));
    }

    /// Blank is the same non-answer as absent, as it is for [`paired_agent`].
    #[test]
    fn a_blank_ssh_host_and_codebase_daemon_still_read_host_paths() {
        // Given
        let meta = SessionMetadata {
            ssh_config_host: Some("  ".to_string()),
            codebase_daemon_instance_id: Some(String::new()),
            ..a_claude_cli_session()
        };

        // When / Then
        assert!(reads_host_paths(&meta));
    }

    fn a_claude_cli_session() -> SessionMetadata {
        SessionMetadata {
            session_type: Some("claude-cli".to_string()),
            ..a_workspace_session()
        }
    }

    /// **chain_child_metadata_records_previous_session_id** — `.session.yaml` must allow optional
    /// `previous_session_id` on [`SessionMetadata`] (PRD: chain child observability).
    #[test]
    fn chain_child_metadata_records_previous_session_id() {
        let sid = "018f1234-5678-7abc-8def-123456789abc";
        let prev = "019f1234-5678-7abc-8def-123456789abc";
        let yaml = format!(
            r#"session_id: {sid}
project_id: proj-chain
created_at: "2026-05-01T12:00:00Z"
updated_at: "2026-05-01T12:00:00Z"
status: active
previous_session_id: {prev}
"#
        );
        assert!(
            serde_yaml::from_str::<SessionMetadata>(&yaml).is_ok(),
            "SessionMetadata must accept optional previous_session_id and deserialize from .session.yaml (PRD session chaining)"
        );
    }

    /// A `.session.yaml` of a session started at `effort` — the minimal record plus that key.
    fn a_record_started_at(effort: &str) -> String {
        format!(
            "session_id: s1\nproject_id: p1\ncreated_at: \"2026-11-12T00:00:00Z\"\nupdated_at: \"2026-11-12T00:00:00Z\"\nstatus: active\nsession_type: claude-cli\neffort: {effort}\n"
        )
    }

    #[test]
    fn a_session_started_at_an_effort_keeps_it_through_a_read_and_a_write() {
        // Given a record of a session started at high effort (`#orchestrators` 3/11)
        let yaml = a_record_started_at("high");

        // When it is read and written back
        let written = serde_yaml::from_str::<SessionMetadata>(&yaml)
            .map_err(|e| e.to_string())
            .and_then(|metadata| serde_yaml::to_string(&metadata).map_err(|e| e.to_string()));

        // Then the effort survives, so a resume can re-apply it
        assert_eq!(
            written.map(|yaml| yaml.lines().any(|line| line == "effort: high")),
            Ok(true)
        );
    }

    #[test]
    fn a_session_started_without_an_effort_writes_no_effort_key() {
        // Given a record written before efforts existed
        let yaml = "session_id: s1\nproject_id: p1\ncreated_at: \"2026-11-12T00:00:00Z\"\nupdated_at: \"2026-11-12T00:00:00Z\"\nstatus: active\n";

        // When it is read and written back
        let metadata: SessionMetadata = serde_yaml::from_str(yaml).expect("legacy metadata parses");
        let written = serde_yaml::to_string(&metadata).expect("it serializes");

        // Then — guard: no key, so an older daemon still reads it
        assert!(!written.contains("effort"), "{written}");
    }
}
