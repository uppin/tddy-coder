//! An agent whose worktree is on a remote target gets its slot files there through the
//! remote-shell port, and its session pointer under the target `$HOME` with its `tddy-tools`
//! wrapper — here the in-memory shell, so nothing is spawned (`#session-isolation` 4/5).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-15-remote-shell-shell-port.md

use std::collections::BTreeMap;
use std::path::PathBuf;

use pretty_assertions::assert_eq;
use tddy_agent_launch::slot_files_over_shell::{
    place_session_pointer_through, write_slot_files_through,
};
use tddy_core::session_pointer::{SessionPointer, SessionPointerOwner};
use tddy_remote_shell_testing::{ExecOutput, FileMode, InMemoryShell};

const WORKTREE: &str = "/home/dev/repo/.worktrees/sess";
const HOOKS_FILE: &str = "/home/dev/repo/.worktrees/sess/.tddy/hooks/sess/claude-settings.json";
const TARGET_HOME: &str = "/home/dev";
const POINTER_FILE: &str = "/home/dev/.tddy/sessions/sess/session.json";
const WRAPPER_FILE: &str = "/home/dev/.tddy/sessions/sess/bin/tddy-tools";
const TARGET_TDDY_TOOLS: &str = "/opt/tddy/tddy-tools";

/// A pointer for an agent that notifies its operator, owned by a daemon on another host.
fn a_session_pointer() -> SessionPointer {
    SessionPointer {
        socket: None,
        repo_dir: PathBuf::from(WORKTREE),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::from([("TDDY_SESSION_ID".to_string(), "sess".to_string())]),
        owner: Some(SessionPointerOwner {
            pid: 4242,
            host: "daemon-host".to_string(),
        }),
    }
}

/// A target answering the session-tooling probe with its `$HOME` and its `tddy-tools`, and
/// succeeding every placement command.
fn a_target_with_session_tooling() -> InMemoryShell {
    let shell = InMemoryShell::new("buildbox");
    shell.answers_when(|request| {
        request
            .command
            .contains("command -v tddy-tools")
            .then(|| ExecOutput::succeeded(format!("HOME={TARGET_HOME}\n{TARGET_TDDY_TOOLS}\n")))
    });
    shell.answers_when(|request| {
        (request.command.contains("mkdir -p") || request.command.contains("chmod +x"))
            .then(|| ExecOutput::succeeded(""))
    });
    shell
}

/// A target with no `tddy-tools` on its login `PATH`: the probe answers its `$HOME` alone.
fn a_target_without_session_tooling() -> InMemoryShell {
    let shell = InMemoryShell::new("buildbox");
    shell.answers_when(|request| {
        request
            .command
            .contains("command -v tddy-tools")
            .then(|| ExecOutput::succeeded(format!("HOME={TARGET_HOME}\n")))
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("mkdir -p")
            .then(|| ExecOutput::succeeded(""))
    });
    shell
}

#[tokio::test]
async fn slot_files_are_written_and_the_session_pointer_lands_under_the_target_home() {
    // Given a remote target, a launch's hooks slot file, and its session pointer
    let shell = a_target_with_session_tooling();
    let slot_files = vec![(PathBuf::from(HOOKS_FILE), b"{\"hooks\":{}}".to_vec())];
    let pointer = a_session_pointer();

    // When both are written through the shell
    write_slot_files_through(&shell, &slot_files)
        .await
        .expect("the slot files are written");
    let placed = place_session_pointer_through(&shell, &pointer, "sess")
        .await
        .expect("the session pointer is placed");

    // Then the target holds the slot file as rendered
    assert_eq!(shell.file(HOOKS_FILE), Some(b"{\"hooks\":{}}".to_vec()));
    assert_eq!(shell.file_mode(HOOKS_FILE), Some(FileMode::TargetDefault));

    // And the pointer, owner-only, under the target `$HOME` — never in the worktree
    assert_eq!(
        placed,
        (
            PathBuf::from(POINTER_FILE),
            Some(PathBuf::from("/home/dev/.tddy/sessions/sess/bin"))
        )
    );
    let on_target: SessionPointer = serde_json::from_slice(
        &shell
            .file(POINTER_FILE)
            .expect("the pointer is on the target"),
    )
    .expect("the pointer on the target is a session pointer");
    assert_eq!(on_target, pointer);
    assert_eq!(shell.file_mode(POINTER_FILE), Some(FileMode::OwnerOnly));
    assert_eq!(shell.file(&format!("{WORKTREE}/.tddy/session.json")), None);

    // And its wrapper, executable, exec'ing the target's `tddy-tools` with the pointer file
    assert_eq!(
        shell
            .file(WRAPPER_FILE)
            .map(|bytes| String::from_utf8(bytes).expect("text")),
        Some(format!(
            "#!/bin/sh\nexec '{TARGET_TDDY_TOOLS}' --session-file '{POINTER_FILE}' \"$@\"\n"
        ))
    );

    // And the only commands it ran were the tooling probe, the directory creation, and the
    // wrapper's `chmod` — no worktree `info/exclude` is touched
    let commands = shell.commands_run();
    assert_eq!(commands.len(), 3, "commands run: {commands:?}");
    assert!(
        commands[0].contains("command -v tddy-tools"),
        "{}",
        commands[0]
    );
    assert!(commands[1].contains("mkdir -p"), "{}", commands[1]);
    assert!(
        commands[1].contains("/home/dev/.tddy/sessions/sess"),
        "{}",
        commands[1]
    );
    assert!(commands[2].contains("chmod +x"), "{}", commands[2]);
    assert!(
        commands
            .iter()
            .all(|command| !command.contains("info/exclude")),
        "no info/exclude: {commands:?}"
    );
}

#[tokio::test]
async fn a_target_without_tddy_tools_gets_the_pointer_but_no_wrapper() {
    // Given a remote target with no `tddy-tools` to wrap
    let shell = a_target_without_session_tooling();
    let pointer = a_session_pointer();

    // When the pointer is placed
    let placed = place_session_pointer_through(&shell, &pointer, "sess")
        .await
        .expect("the session pointer is placed");

    // Then the pointer is there, owner-only, and no wrapper clutters the agent's `PATH`
    assert_eq!(placed, (PathBuf::from(POINTER_FILE), None));
    let on_target: SessionPointer = serde_json::from_slice(
        &shell
            .file(POINTER_FILE)
            .expect("the pointer is on the target"),
    )
    .expect("the pointer on the target is a session pointer");
    assert_eq!(on_target, pointer);
    assert_eq!(shell.file_mode(POINTER_FILE), Some(FileMode::OwnerOnly));
    assert_eq!(shell.file(WRAPPER_FILE), None);
}
