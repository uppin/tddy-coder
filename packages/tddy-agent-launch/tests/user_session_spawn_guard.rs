//! The guard over this crate's own production code: a process started for a user session is the
//! spawn backend's to start — on a supervised host the supervisor, as the session's user — never a
//! process this daemon builds itself.
//!
//! This crate starts, resumes and opens tabs on sessions, so a local process built here runs as the
//! daemon's own account. On a supervised host that account can neither become the session's user nor
//! reach their home or repository (a Cursor start failed on exactly that: `agent create-chat` spawned
//! in-process, `Permission denied`). The guard fails on any new local process, and on any new mint on
//! this host that names no user shell; each allowed site carries the reason it is safe.

use std::path::Path;

use tddy_fs::testing::{production_code_in, ProductionLine};

/// A local process built in production code.
const LOCAL_PROCESS: [&str; 3] = ["Command::new(", "CommandBuilder::new(", ".spawn_command("];

/// A conversation started on this host with no user shell to mint through
/// (`ConversationStart::as_user`), so a minted one would be minted in-process.
const MINT_WITHOUT_THE_USERS_SHELL: &str = "as_user: None";

/// A site allowed to match, and why it never runs a user session's process as this daemon.
struct Allowed {
    file: &'static str,
    code: &'static str,
    reason: &'static str,
}

const ALLOWED: &[Allowed] = &[
    Allowed {
        file: "src/start_cut_branch.rs",
        code: "let present = Command::new(\"git\")",
        reason: "CutBranch::delete_here: only when CutBranch::as_user is None — no supervisor \
                 brokers this host, or the session's user is this daemon's own; a supervised \
                 user's branch is deleted through their shell",
    },
    Allowed {
        file: "src/start_cut_branch.rs",
        code: "let out = Command::new(\"git\")",
        reason: "CutBranch::delete_here, as above",
    },
    Allowed {
        file: "src/cli_session_pointer.rs",
        code: "std::process::Command::new(\"git\")",
        reason: "inside_a_git_checkout: called only by session_hooks_worktree::prepare_locally, \
                 which runs only when the start has no user shell (as_user is None); a supervised \
                 user's worktree is prepared through their shell (prepare_through)",
    },
    Allowed {
        file: "src/opencode_cli_spawn/restore_tabs/new_target_tab.rs",
        code: "as_user: None,",
        reason: "a target tab mints on its target, through the target's shell (`target: Some`), \
                 never on this host",
    },
    Allowed {
        file: "src/opencode_cli_spawn/restore_tabs/new_tab.rs",
        code: "as_user: None,",
        reason: "TODO(supervised-agent-tab), the tabs PR: a new agent tab has no OS user threaded \
                 to it yet, so it resolves its binary and mints as this daemon; removed when tabs \
                 take the session's user",
    },
];

fn is_allowed(line: &ProductionLine) -> bool {
    ALLOWED
        .iter()
        .any(|allowed| line.file == Path::new(allowed.file) && line.code.trim() == allowed.code)
}

fn guarded(line: &ProductionLine) -> bool {
    LOCAL_PROCESS
        .iter()
        .any(|pattern| line.code.contains(pattern))
        || line.code.contains(MINT_WITHOUT_THE_USERS_SHELL)
}

/// A unit-test file of this crate's (`*_tests.rs`, `tests.rs`), included by its parent under
/// `#[cfg(test)] mod`, so its own text carries no `cfg(test)` to be skipped by.
fn is_a_test_file(line: &ProductionLine) -> bool {
    line.file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == "tests.rs" || name.ends_with("_tests.rs"))
}

fn the_guarded_lines() -> Vec<ProductionLine> {
    production_code_in(Path::new(env!("CARGO_MANIFEST_DIR")))
        .into_iter()
        .filter(|line| !is_a_test_file(line) && guarded(line))
        .collect()
}

#[test]
fn no_user_session_process_is_built_by_this_daemon_outside_the_allowed_sites() {
    // When this crate's production code is read
    let unexplained: Vec<String> = the_guarded_lines()
        .iter()
        .filter(|line| !is_allowed(line))
        .map(ToString::to_string)
        .collect();

    // Then every local process and every mint without a user shell is one the list explains
    assert_eq!(
        unexplained,
        Vec::<String>::new(),
        "start a user session's process through the spawn backend (an OsUserShell / the session's \
         `as_user`), or add the site to ALLOWED with the reason it never runs as this daemon for \
         another user"
    );
}

#[test]
fn every_allowed_site_is_still_there() {
    // When this crate's production code is read
    let lines = the_guarded_lines();

    // Then no allowance outlives its site — a stale entry would let a new one in unexplained
    let stale: Vec<String> = ALLOWED
        .iter()
        .filter(|allowed| {
            !lines.iter().any(|line| {
                line.file == Path::new(allowed.file) && line.code.trim() == allowed.code
            })
        })
        .map(|allowed| format!("{}: {} ({})", allowed.file, allowed.code, allowed.reason))
        .collect();
    assert_eq!(stale, Vec::<String>::new());
}
