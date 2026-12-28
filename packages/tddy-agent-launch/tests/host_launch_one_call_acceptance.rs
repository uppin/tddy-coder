//! A target start in one remote call (#host-launch 3/5): the manifest is framed for a
//! pty, the hash gate fails hard naming `legacy_connect`, and a ready host is started
//! with exactly one call. Feature:
//! docs/dev/1-WIP/2026-12-13-host-launch-one-call-start-prd.md

use pretty_assertions::assert_eq;
use tddy_agent_launch::launch_manifest::{
    frame_manifest, launch_target_session, resume_via_launch_script, start_via_launch_script,
    unframe_manifest, LaunchManifest, LaunchScriptResult, LaunchStartError, LegacyTargetLaunch,
    ManifestFile,
};
use tddy_remote_shell::RemoteShell as _;
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell, ShellCall};

fn a_manifest() -> LaunchManifest {
    LaunchManifest {
        session_id: "session-1".to_string(),
        worktree_path: "/home/coder/work/tree".to_string(),
        files: vec![ManifestFile {
            path: ".tddy/prompt.md".to_string(),
            contents: "build the thing\nwith a second line".to_string(),
            executable: false,
        }],
        agent_argv: vec!["claude".to_string(), "--print".to_string()],
        environment: [("TDDY_SESSION".to_string(), "session-1".to_string())]
            .into_iter()
            .collect(),
        expected_script_sha256: "abc123".to_string(),
        worktree_scripts: vec![],
    }
}

#[test]
fn a_framed_manifest_round_trips_through_a_ptys_newline_translation() {
    // Given a framed manifest, as the daemon sends it on the one call's stdin
    let framed = frame_manifest(&a_manifest());

    // When a pty's onlcr has rewritten every newline as CRLF, as coder ssh does
    let through_pty = String::from_utf8(framed)
        .expect("the frame is text")
        .replace('\n', "\r\n")
        .into_bytes();

    // Then the script side still reads the exact manifest back
    assert_eq!(
        unframe_manifest(&through_pty).expect("the manifest unframes"),
        a_manifest()
    );
}

#[test]
fn a_frame_names_its_lengths_and_end_so_a_pty_never_has_to_deliver_eof() {
    // When a manifest is framed
    let framed = String::from_utf8(frame_manifest(&a_manifest())).expect("the frame is text");

    // Then it opens with both lengths and closes with the end marker
    assert!(framed.starts_with("TDDY-MANIFEST "), "{framed}");
    assert!(framed.trim_end().ends_with("TDDY-MANIFEST-END"), "{framed}");
}

#[tokio::test]
async fn a_ready_host_is_started_with_exactly_one_remote_call() {
    // Given a host whose installed script matches the cached hash, answering the
    // start command with a result line
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session",
        ExecOutput::succeeded("{\"tmux_session\":\"tddy-session-1\",\"agent_pid\":4242}"),
    );

    // When the session is started through the script
    let result = start_via_launch_script(&shell, &a_manifest(), Some("abc123"))
        .await
        .expect("the start succeeds");

    // Then it made one call, to the start script, carrying the framed manifest, and
    // the script's answer is the launch result
    assert_eq!(result.tmux_session, "tddy-session-1");
    assert_eq!(result.agent_pid, Some(4242));
    let calls = shell.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    match &calls[0] {
        ShellCall::Exec(request) => {
            assert_eq!(request.command, "~/.tddy/bin/tddy-start-session");
            let stdin = request
                .stdin
                .clone()
                .expect("the call carries the manifest");
            assert_eq!(
                unframe_manifest(&stdin).expect("the stdin unframes"),
                a_manifest()
            );
        }
        other => panic!("expected one exec call, got {other:?}"),
    }
}

#[tokio::test]
async fn a_host_with_no_installed_script_fails_naming_legacy_connect_and_makes_no_call() {
    // Given a host with nothing recorded installed
    let shell = InMemoryShell::new("target");

    // When a start is asked for
    let start = start_via_launch_script(&shell, &a_manifest(), None).await;

    // Then it fails naming the explicit retry, and no call was made — nothing fell back
    let error = start.expect_err("the start must fail").to_string();
    assert!(error.contains("legacy_connect"), "{error}");
    assert!(shell.calls().is_empty(), "{:?}", shell.calls());
}

#[tokio::test]
async fn a_stale_installed_script_fails_naming_legacy_connect_and_makes_no_call() {
    // Given a host whose installed copy is an older body than the cached one
    let shell = InMemoryShell::new("target");

    // When a start is asked for
    let start = start_via_launch_script(&shell, &a_manifest(), Some("old999")).await;

    // Then it fails the same way, before any call
    let error = start.expect_err("the start must fail").to_string();
    assert!(error.contains("legacy_connect"), "{error}");
    assert!(shell.calls().is_empty(), "{:?}", shell.calls());
}

/// A legacy launch that, like today's path, places each file with its own call.
struct ManyCallLegacy {
    shell: InMemoryShell,
}

#[async_trait::async_trait]
impl LegacyTargetLaunch for ManyCallLegacy {
    async fn launch_legacy(
        &self,
        manifest: &LaunchManifest,
    ) -> Result<LaunchScriptResult, LaunchStartError> {
        for file in &manifest.files {
            self.shell
                .exec(tddy_remote_shell::ExecRequest::new(format!(
                    "cat > {}",
                    file.path
                )))
                .await
                .map_err(|error| LaunchStartError::ScriptFailed(error.to_string()))?;
        }
        self.shell
            .exec(tddy_remote_shell::ExecRequest::new("tmux new-session"))
            .await
            .map_err(|error| LaunchStartError::ScriptFailed(error.to_string()))?;
        Ok(LaunchScriptResult {
            tmux_session: "legacy-tmux".to_string(),
            agent_pid: None,
        })
    }
}

#[tokio::test]
async fn legacy_connect_runs_the_many_call_path_and_never_the_script() {
    // Given a ready host, a shell answering every command, and a legacy path
    let shell = InMemoryShell::new("target");
    shell.answers_when(|_| Some(ExecOutput::succeeded("")));
    let legacy = ManyCallLegacy {
        shell: shell.clone(),
    };

    // When the caller explicitly sets legacy_connect
    let result = launch_target_session(&shell, &a_manifest(), Some("abc123"), true, &legacy, false)
        .await
        .expect("the legacy start succeeds");

    // Then the legacy path ran (more than one call, as today) and the start script
    // was never called
    assert_eq!(result.tmux_session, "legacy-tmux");
    let commands: Vec<String> = shell
        .calls()
        .iter()
        .filter_map(|call| match call {
            ShellCall::Exec(request) => Some(request.command.clone()),
            _ => None,
        })
        .collect();
    assert!(commands.len() > 1, "{commands:?}");
    assert!(
        commands.iter().all(|c| !c.contains("tddy-start-session")),
        "{commands:?}"
    );
}

#[tokio::test]
async fn launch_target_session_routes_a_resume_to_the_scripts_resume_mode() {
    // Given a ready host answering only the script's resume mode
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session --resume",
        ExecOutput::succeeded("{\"tmux_session\":\"tddy-session-1\",\"agent_pid\":777}"),
    );
    struct Unreachable;
    #[async_trait::async_trait]
    impl LegacyTargetLaunch for Unreachable {
        async fn launch_legacy(
            &self,
            _manifest: &LaunchManifest,
        ) -> Result<LaunchScriptResult, LaunchStartError> {
            panic!("the one-call launch never takes the legacy path");
        }
    }

    // When a resume goes through the dispatch
    let result = launch_target_session(
        &shell,
        &a_manifest(),
        Some("abc123"),
        false,
        &Unreachable,
        true,
    )
    .await
    .expect("the resume succeeds");

    // Then the script's resume mode ran it, exactly once
    assert_eq!(result.agent_pid, Some(777));
    assert_eq!(shell.calls().len(), 1, "{:?}", shell.calls());
}

#[tokio::test]
async fn a_resume_on_a_ready_host_is_also_exactly_one_remote_call() {
    // Given a ready host answering the script's resume mode
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session --resume",
        ExecOutput::succeeded("{\"tmux_session\":\"tddy-session-1\",\"agent_pid\":777}"),
    );

    // When the session is resumed through the script
    let result = resume_via_launch_script(&shell, &a_manifest(), Some("abc123"))
        .await
        .expect("the resume succeeds");

    // Then one call carried the framed manifest in resume mode
    assert_eq!(result.agent_pid, Some(777));
    let calls = shell.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    match &calls[0] {
        ShellCall::Exec(request) => {
            assert_eq!(request.command, "~/.tddy/bin/tddy-start-session --resume");
            assert!(request.stdin.is_some(), "the resume carries the manifest");
        }
        other => panic!("expected one exec call, got {other:?}"),
    }
}

#[tokio::test]
async fn a_failed_start_script_fails_the_start_with_its_own_words() {
    // Given a ready host whose start script exits non-zero
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session",
        ExecOutput::exited(2, "tmux is missing on this host"),
    );

    // When the session is started
    let start = start_via_launch_script(&shell, &a_manifest(), Some("abc123")).await;

    // Then the start fails carrying what the script said
    let error = start.expect_err("the start must fail").to_string();
    assert!(error.contains("tmux is missing"), "{error}");
}
