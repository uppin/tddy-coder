//! A session's agent session home: the user's own `~/.tddy/sessions/<id>`, written as that user
//! through their shell, on a supervised host; the daemon's own session directory everywhere else.
#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_remote_shell::RemoteShell;
use tddy_remote_shell_testing::{ExecOutput, FileMode, InMemoryShell};

use super::{agent_session_home_for, AgentSessionHome, UserSessionHome};

const SESSION_ID: &str = "01a2b3c4-radxa-smoke";
const MANTAS_HOME: &str = "/home/mantas";

/// `mantas`'s shell on this host, as the supervisor relays it: every directory, permission and
/// removal command succeeds, and is recorded.
fn mantas_shell() -> InMemoryShell {
    let shell = InMemoryShell::new("os-user:mantas");
    shell.answers_when(|request| {
        let command = &request.command;
        (command.contains("mkdir") || command.contains("chmod") || command.contains("rm -rf"))
            .then(|| ExecOutput::succeeded(""))
    });
    shell
}

fn mantas_session_home(shell: &InMemoryShell) -> UserSessionHome {
    UserSessionHome::new(
        Arc::new(shell.clone()) as Arc<dyn RemoteShell>,
        Path::new(MANTAS_HOME),
        SESSION_ID,
    )
}

fn in_mantas_session_home(name: &str) -> PathBuf {
    Path::new(MANTAS_HOME)
        .join(".tddy/sessions")
        .join(SESSION_ID)
        .join(name)
}

fn the_command_containing(shell: &InMemoryShell, needle: &str) -> Option<String> {
    shell
        .commands_run()
        .into_iter()
        .find(|command| command.contains(needle))
}

fn the_test_processes_own_user() -> String {
    let out = std::process::Command::new("id")
        .arg("-un")
        .output()
        .expect("`id -un` runs");
    String::from_utf8(out.stdout)
        .expect("a user name is UTF-8")
        .trim()
        .to_string()
}

#[test]
fn a_users_session_home_is_in_their_own_tddy_home() {
    // Given mantas's shell on this host
    let shell = mantas_shell();

    // When the session home of one of mantas's sessions is named
    let home = mantas_session_home(&shell);

    // Then it is mantas's own ~/.tddy/sessions/<session id>, never the daemon's data directory
    assert_eq!(
        home.dir(),
        Path::new("/home/mantas/.tddy/sessions/01a2b3c4-radxa-smoke")
    );
}

#[tokio::test]
async fn an_owner_only_file_is_written_as_the_user_in_their_session_home() {
    // Given mantas's session home, reached through mantas's shell
    let shell = mantas_shell();
    let home = mantas_session_home(&shell);

    // When the session's agent token is written there
    let written = home
        .write_owner_only("agent-session-token", b"the-agent-token")
        .await
        .map_err(|status| status.message);

    // Then mantas's shell wrote it, owner-only, at ~/.tddy/sessions/<id>/agent-session-token
    let path = in_mantas_session_home("agent-session-token");
    assert_eq!(
        (
            written,
            shell.file(&path.to_string_lossy()),
            shell.file_mode(&path.to_string_lossy()),
        ),
        (
            Ok(path.clone()),
            Some(b"the-agent-token".to_vec()),
            Some(FileMode::OwnerOnly),
        )
    );
}

#[tokio::test]
async fn the_session_home_directory_is_created_owner_only_by_the_user() {
    // Given mantas's session home, not yet created
    let shell = mantas_shell();
    let home = mantas_session_home(&shell);

    // When the first file is written there
    home.write_owner_only("session.json", b"{}")
        .await
        .map_err(|status| status.message)
        .expect("the pointer is written");

    // Then the directory was made by mantas's shell under an owner-only umask
    let mkdir = the_command_containing(&shell, "mkdir -p").unwrap_or_default();
    assert_eq!(
        (
            mkdir.contains("umask 077"),
            mkdir.contains("'/home/mantas/.tddy/sessions/01a2b3c4-radxa-smoke'"),
        ),
        (true, true),
        "the directory command run as mantas: {mkdir}"
    );
}

#[tokio::test]
async fn an_executable_is_written_as_the_user_and_made_runnable() {
    // Given mantas's session home
    let shell = mantas_shell();
    let home = mantas_session_home(&shell);

    // When the per-session tddy-tools wrapper is written there
    let written = home
        .write_executable("bin/tddy-tools", b"#!/bin/sh\nexec tddy-tools\n")
        .await
        .map_err(|status| status.message);

    // Then mantas's shell wrote it and made it executable, in mantas's bin directory
    let path = in_mantas_session_home("bin/tddy-tools");
    let chmod = the_command_containing(&shell, "chmod").unwrap_or_default();
    assert_eq!(
        (
            written,
            shell.file(&path.to_string_lossy()).is_some(),
            chmod.contains(&format!("'{}'", path.display())),
        ),
        (Ok(path.clone()), true, true),
        "the permission command run as mantas: {chmod}"
    );
}

#[tokio::test]
async fn a_file_the_users_session_home_holds_is_read_as_the_user() {
    // Given mantas's session home holding a token file a previous daemon renewed
    let shell = mantas_shell();
    shell.has_file(
        in_mantas_session_home("agent-session-token").to_string_lossy(),
        b"the-renewed-token".to_vec(),
        FileMode::OwnerOnly,
    );
    let home = mantas_session_home(&shell);

    // When it is read
    let read = home
        .read("agent-session-token")
        .await
        .map_err(|status| status.message);

    // Then mantas's shell read it
    assert_eq!(read, Ok(Some(b"the-renewed-token".to_vec())));
}

#[tokio::test]
async fn a_file_the_users_session_home_lacks_reads_as_none() {
    // Given mantas's session home with no token file in it
    let shell = mantas_shell();
    let home = mantas_session_home(&shell);

    // When the token file is read
    let read = home
        .read("agent-session-token")
        .await
        .map_err(|status| status.message);

    // Then there is none — not an error
    assert_eq!(read, Ok(None));
}

#[tokio::test]
async fn removing_a_users_session_home_removes_it_as_the_user() {
    // Given mantas's session home
    let shell = mantas_shell();
    let home = mantas_session_home(&shell);

    // When the session is deleted and its home removed
    let removed = home.remove_all().await.map_err(|status| status.message);

    // Then mantas's shell removed exactly that directory
    let rm = the_command_containing(&shell, "rm -rf").unwrap_or_default();
    assert_eq!(
        (
            removed,
            rm.contains("'/home/mantas/.tddy/sessions/01a2b3c4-radxa-smoke'")
        ),
        (Ok(()), true),
        "the removal run as mantas: {rm}"
    );
}

#[test]
fn a_session_running_as_this_daemons_own_user_keeps_its_agent_files_in_the_daemon_session_dir() {
    // Given a session whose OS user is this process's own user, on a host no supervisor brokers
    let os_user = the_test_processes_own_user();
    let daemon_session_dir = Path::new("/var/lib/tddy/.tddy/sessions/01a2b3c4-radxa-smoke");

    // When its agent session home is resolved
    let home = agent_session_home_for(
        &tddy_fs_testing::disk_fs(),
        &os_user,
        SESSION_ID,
        daemon_session_dir,
    )
    .map_err(|status| status.message)
    .expect("this daemon's own user has an agent session home");

    // Then it is the daemon's own session directory, exactly as before
    assert!(
        matches!(&home, AgentSessionHome::Daemon(dir) if dir == daemon_session_dir),
        "resolved to {}",
        home.dir().display()
    );
}
