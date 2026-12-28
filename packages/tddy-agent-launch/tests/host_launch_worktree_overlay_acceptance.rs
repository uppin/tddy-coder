//! The per-worktree overlay in a one-call start (#host-launch 5/5): the manifest
//! carries the worktree set, the start script installs it inside the same one call,
//! and the agent's PATH finds the worktree bin first. Feature:
//! docs/dev/1-WIP/2026-12-13-host-launch-worktree-overlay-prd.md

use pretty_assertions::assert_eq;
use tddy_agent_launch::launch_manifest::{
    frame_manifest, start_via_launch_script, target_agent_path, unframe_manifest, LaunchManifest,
    ManifestFile,
};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell, ShellCall};

fn a_manifest_with_a_worktree_script() -> LaunchManifest {
    LaunchManifest {
        session_id: "session-1".to_string(),
        worktree_path: "/home/coder/work/tree".to_string(),
        files: vec![],
        agent_argv: vec!["claude".to_string()],
        environment: Default::default(),
        expected_script_sha256: "abc123".to_string(),
        worktree_scripts: vec![ManifestFile {
            path: "repo-tool".to_string(),
            contents: "#!/bin/bash\necho repo".to_string(),
            executable: false,
        }],
    }
}

#[test]
fn a_manifest_carries_the_worktree_set_through_the_frame() {
    // Given a manifest with a worktree script, framed for the one call
    let framed = frame_manifest(&a_manifest_with_a_worktree_script());

    // Then the script side reads the worktree set back whole
    let read = unframe_manifest(&framed).expect("the manifest unframes");
    assert_eq!(read.worktree_scripts.len(), 1);
    assert_eq!(read.worktree_scripts[0].path, "repo-tool");
    assert_eq!(read.worktree_scripts[0].contents, "#!/bin/bash\necho repo");
}

#[test]
fn the_agent_path_finds_the_worktree_bin_before_the_host_bin() {
    // When the launched agent's PATH is built for a worktree
    let path = target_agent_path("/home/coder/work/tree");

    // Then the worktree's .tddy/bin leads, the host's follows, the inherited path last
    assert_eq!(path, "/home/coder/work/tree/.tddy/bin:~/.tddy/bin:$PATH");
}

#[test]
fn the_shipped_example_installs_the_worktree_set_before_it_starts_the_agent() {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt as _;

    // Given the shipped Coder example, a fake tmux that records whether the
    // worktree script was already executable when the agent start was invoked,
    // and a framed manifest carrying a file and a worktree script
    let dir = tempfile::tempdir().expect("a scratch target");
    let worktree = dir.path().join("tree");
    std::fs::create_dir_all(&worktree).expect("the worktree");
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).expect("a fake-bin dir");
    let marker = dir.path().join("tmux-saw-overlay");
    let fake_tmux = bin.join("tmux");
    std::fs::write(
        &fake_tmux,
        format!(
            "#!/bin/bash\nif [ -x \"{}/.tddy/bin/repo-tool\" ]; then echo executable > \"{}\"; else echo missing > \"{}\"; fi\n",
            worktree.display(),
            marker.display(),
            marker.display()
        ),
    )
    .expect("the fake tmux is written");
    std::fs::set_permissions(&fake_tmux, std::fs::Permissions::from_mode(0o755))
        .expect("the fake tmux is executable");
    let script = dir.path().join("tddy-start-session");
    std::fs::write(
        &script,
        tddy_host_roster::example_launch_script(tddy_host_roster::RosterHostKind::Coder)
            .expect("a Coder example"),
    )
    .expect("the example is installed");
    let mut manifest = a_manifest_with_a_worktree_script();
    manifest.worktree_path = worktree.to_string_lossy().into_owned();
    manifest.files = vec![ManifestFile {
        path: "note.txt".to_string(),
        contents: "hello\n".to_string(),
        executable: false,
    }];

    // When the example runs with the framed manifest on stdin
    let mut child = std::process::Command::new("bash")
        .arg(&script)
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the example runs");
    child
        .stdin
        .as_mut()
        .expect("stdin is piped")
        .write_all(&frame_manifest(&manifest))
        .expect("the manifest is sent");
    let output = child.wait_with_output().expect("the example finishes");

    // Then it succeeded, the worktree script and the manifest file are byte-exact
    // in place, the script is executable, and the agent start (tmux) already saw
    // it executable — the overlay landed before the agent started
    assert!(
        output.status.success(),
        "example failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let installed = worktree.join(".tddy/bin/repo-tool");
    assert_eq!(
        std::fs::read(&installed).expect("the worktree script is installed"),
        b"#!/bin/bash\necho repo"
    );
    let mode = std::fs::metadata(&installed)
        .expect("its metadata")
        .permissions()
        .mode();
    assert!(
        mode & 0o111 != 0,
        "the worktree script is executable: {mode:o}"
    );
    assert_eq!(
        std::fs::read(worktree.join("note.txt")).expect("the manifest file is placed"),
        b"hello\n"
    );
    assert_eq!(
        std::fs::read_to_string(&marker)
            .expect("the agent start was invoked")
            .trim(),
        "executable"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().expect("a result line");
    let result: serde_json::Value = serde_json::from_str(last).expect("the result is JSON");
    assert!(
        result["tmux_session"]
            .as_str()
            .expect("a tmux session")
            .contains("session-1"),
        "{result}"
    );
}

#[tokio::test]
async fn a_start_with_a_worktree_set_still_makes_one_call_and_carries_the_set() {
    // Given a ready host answering the start script
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session",
        ExecOutput::succeeded("{\"tmux_session\":\"tddy-session-1\",\"agent_pid\":31}"),
    );

    // When the session starts
    let manifest = a_manifest_with_a_worktree_script();
    let result = start_via_launch_script(&shell, &manifest, Some("abc123"))
        .await
        .expect("the start succeeds");

    // Then one call carried the whole manifest, worktree set included: the overlay
    // install costs no second call
    assert_eq!(result.tmux_session, "tddy-session-1");
    let calls = shell.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    match &calls[0] {
        ShellCall::Exec(request) => {
            let stdin = request.stdin.clone().expect("the manifest is carried");
            let carried = unframe_manifest(&stdin).expect("the stdin unframes");
            assert_eq!(carried.worktree_scripts, manifest.worktree_scripts);
        }
        other => panic!("expected one exec call, got {other:?}"),
    }
}
