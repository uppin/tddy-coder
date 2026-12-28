//! A framed manifest through a real pty (#host-launch 3/5): `script(1)` allocates a
//! pty whose `onlcr` rewrites every `\n` the command prints as `\r\n`, the way a
//! Coder workspace's pty rewrites the one call's stdin and the script's answer.
//! Linux-only: BSD `script` takes different flags.

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::io::Write as _;

use pretty_assertions::assert_eq;
use tddy_agent_launch::launch_manifest::{
    frame_manifest, start_via_launch_script, unframe_manifest, LaunchManifest, ManifestFile,
};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};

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
            .collect::<BTreeMap<_, _>>(),
        expected_script_sha256: "abc123".to_string(),
        worktree_scripts: vec![],
    }
}

/// `bytes` through a real pty: `cat` prints them back, the pty's `onlcr` rewriting
/// each newline. Echo is off, so the output is only what the command printed — the
/// script's stdin echo never reaches a test assertion, as it never reaches the
/// script's own read.
fn run_through_a_pty(bytes: &[u8]) -> Vec<u8> {
    let mut child = std::process::Command::new("script")
        .args(["-qec", "stty -echo; cat", "/dev/null"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("script(1) runs the pty");
    child
        .stdin
        .as_mut()
        .expect("the pty takes stdin")
        .write_all(bytes)
        .expect("the frame reaches the pty");
    let output = child
        .wait_with_output()
        .expect("the pty command ends once its stdin closes");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn a_framed_manifest_survives_a_real_ptys_newline_translation() {
    // Given a framed manifest, as the daemon sends it on the one call's stdin
    let framed = frame_manifest(&a_manifest());

    // When it crosses a real pty, whose onlcr rewrites every newline as CRLF
    let through_pty = run_through_a_pty(&framed);

    // Then the pty really did translate something, and the script side still reads
    // the exact manifest back
    assert!(
        through_pty.contains(&b'\r'),
        "the pty translated newlines: {through_pty:?}"
    );
    assert_eq!(
        unframe_manifest(&through_pty).expect("the manifest unframes"),
        a_manifest()
    );
}

#[tokio::test]
async fn a_result_line_crossing_a_pty_reads_back_as_the_launch_result() {
    // Given a host answering the start command the way a pty-backed transport
    // delivers it, its result line ending in CRLF
    let shell = InMemoryShell::new("target");
    shell.answers(
        "~/.tddy/bin/tddy-start-session",
        ExecOutput::succeeded("{\"tmux_session\":\"tddy-session-1\",\"agent_pid\":4242}\r\n"),
    );

    // When the session is started through the script
    let result = start_via_launch_script(&shell, &a_manifest(), Some("abc123"))
        .await
        .expect("the start succeeds");

    // Then the translated result line still reads as the launch result
    assert_eq!(result.tmux_session, "tddy-session-1");
    assert_eq!(result.agent_pid, Some(4242));
}
