//! A split agent's pointer, placed in its session dir with its wrapper and removed when it
//! exits (`#session-isolation` 4/5).

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use tddy_cli_sessions::cli_session_manager::ExitHook;
use tddy_core::session_pointer::{SessionPointer, SessionPointerOwner, SESSION_POINTER_FILENAME};
use tddy_session_split::split_ports::SplitSessionPointers;

use super::HostSplitSessionPointers;

/// A split agent's pointer, naming the codebase session it reaches.
fn a_split_pointer(context_dir: &std::path::Path) -> SessionPointer {
    SessionPointer {
        socket: None,
        repo_dir: context_dir.to_path_buf(),
        session_dir: None,
        remote: [(
            "TDDY_REMOTE_SESSION_ID".to_string(),
            "the-codebase-session".to_string(),
        )]
        .into(),
        notify: Default::default(),
        owner: Some(SessionPointerOwner::this_process()),
    }
}

const REAL_TDDY_TOOLS: &str = "/opt/tddy/tddy-tools";

/// An exit hook of the spawn's own, recording that it ran.
fn an_exit_hook_recording_into(ran: &Arc<Mutex<bool>>) -> ExitHook {
    let ran = Arc::clone(ran);
    Box::new(move |_| {
        Box::pin(async move {
            *ran.lock().unwrap() = true;
        })
    })
}

async fn the_agent_exits(hook: ExitHook) {
    hook(Arc::new(Mutex::new(
        tddy_task_terminal::TerminalCapture::new(),
    )))
    .await;
}

#[test]
fn a_split_agents_session_dir_holds_its_pointer_owner_only_with_its_wrapper() {
    // Given a split agent's session dir and context dir (which is no checkout)
    let session_dir = tempfile::tempdir().expect("a session dir");
    let context_dir = tempfile::tempdir().expect("a context dir");
    let pointer = a_split_pointer(context_dir.path());

    // When its pointer is placed
    HostSplitSessionPointers {
        fs: tddy_fs_testing::disk_fs(),
    }
    .place(
        &pointer,
        session_dir.path(),
        std::path::Path::new(REAL_TDDY_TOOLS),
        None,
    )
    .expect("the pointer is placed");

    // Then the session dir holds it, readable by its owner alone, with its executable wrapper —
    // and the context dir holds nothing
    let path = session_dir.path().join(SESSION_POINTER_FILENAME);
    let wrapper = session_dir.path().join("bin/tddy-tools");
    let written: Option<(SessionPointer, u32)> = std::fs::read(&path).ok().map(|bytes| {
        (
            serde_json::from_slice(&bytes).expect("the pointer is JSON"),
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        )
    });
    assert_eq!(written, Some((pointer, 0o600)));
    assert_eq!(
        (
            std::fs::metadata(&wrapper).unwrap().permissions().mode() & 0o777,
            std::fs::read_to_string(&wrapper).unwrap(),
            context_dir.path().join(".tddy/session.json").exists(),
        ),
        (
            0o755,
            format!(
                "#!/bin/sh\nexec '{}' --session-file '{}' \"$@\"\n",
                REAL_TDDY_TOOLS,
                path.display()
            ),
            false,
        )
    );
}

#[tokio::test]
async fn a_split_agents_pointer_is_removed_when_it_exits() {
    // Given a placed split pointer, and a spawn with an exit hook of its own
    let session_dir = tempfile::tempdir().expect("a session dir");
    let context_dir = tempfile::tempdir().expect("a context dir");
    let ran = Arc::new(Mutex::new(false));
    let hook = HostSplitSessionPointers {
        fs: tddy_fs_testing::disk_fs(),
    }
    .place(
        &a_split_pointer(context_dir.path()),
        session_dir.path(),
        std::path::Path::new(REAL_TDDY_TOOLS),
        Some(an_exit_hook_recording_into(&ran)),
    )
    .expect("the pointer is placed")
    .expect("an exit hook");
    let path = session_dir.path().join(SESSION_POINTER_FILENAME);
    assert!(
        path.exists(),
        "the pointer must be placed before the agent exits"
    );

    // When the agent exits
    the_agent_exits(hook).await;

    // Then the pointer is gone, and the spawn's own hook still ran
    assert_eq!((path.exists(), *ran.lock().unwrap()), (false, true));
}

#[test]
fn a_split_agents_pointer_is_removed_when_its_spawn_fails() {
    // Given a placed split pointer whose agent never started
    let session_dir = tempfile::tempdir().expect("a session dir");
    let context_dir = tempfile::tempdir().expect("a context dir");
    HostSplitSessionPointers {
        fs: tddy_fs_testing::disk_fs(),
    }
    .place(
        &a_split_pointer(context_dir.path()),
        session_dir.path(),
        std::path::Path::new(REAL_TDDY_TOOLS),
        None,
    )
    .expect("the pointer is placed");
    let path = session_dir.path().join(SESSION_POINTER_FILENAME);

    // When the spawn's failure removes it
    HostSplitSessionPointers {
        fs: tddy_fs_testing::disk_fs(),
    }
    .remove(session_dir.path());

    // Then the session dir holds no pointer
    assert_eq!(path.exists(), false);
}
