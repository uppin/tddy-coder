//! Spawn guard over `tddy-worktree-service` production code: every in-process `Command::new` /
//! `CommandBuilder::new` / `.spawn_command` / `git_command` site must be explicitly accounted for
//! here so no new daemon-side spawn against a user's repository slips in unnoticed on supervised
//! hosts.
//!
//! Entries marked as known debt track remaining in-process git / `df` calls slated for the
//! per-user service follow-up (`tddy-userd`); `every_allowed_site_is_still_there` fails when a
//! site is removed so debt entries are cleaned up as they disappear.

use std::path::Path;

use tddy_fs_testing::{production_code_in, ProductionLine};

const LOCAL_PROCESS: [&str; 4] = [
    "Command::new(",
    "CommandBuilder::new(",
    ".spawn_command(",
    "git_command(",
];

struct Allowed {
    file: &'static str,
    code: &'static str,
    reason: &'static str,
}

const ALLOWED: &[Allowed] = &[
    Allowed {
        file: "src/bazel_cache.rs",
        code: "let output = std::process::Command::new(\"sh\")",
        reason: "the Bazel caches of this daemon's own account: supervised close/delete paths \
                 route through `bazel_cache::release_via_shell` (`OsUserShell`)",
    },
    Allowed {
        file: "src/filesystem_space.rs",
        code: "let output = std::process::Command::new(\"df\")",
        reason: "known debt (tddy-userd): host disk space probe runs `df` in-process; fails on \
                 0700 user homes when supervised",
    },
    Allowed {
        file: "src/home_worktree.rs",
        code: "let output = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): project-home worktree git call runs in-process",
    },
    Allowed {
        file: "src/remote_git_service/child_relay.rs",
        code: "let mut command = tokio::process::Command::new(program);",
        reason: "known debt (tddy-userd): local git pack-protocol relay runs in-process",
    },
    Allowed {
        file: "src/session_git_ops/run.rs",
        code: "let mut command = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): inspector/session git verbs run in-process",
    },
    Allowed {
        file: "src/worktree_diff.rs",
        code: "let out = match tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): worktree diff read runs in-process",
    },
    Allowed {
        file: "src/worktree_files.rs",
        code: "let out = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): worktree file listing / status read runs in-process",
    },
    Allowed {
        file: "src/worktree_measurement.rs",
        code: "let mut command = tddy_git_exec::git_command().map_err(|e| e.to_string())?;",
        reason: "known debt (tddy-userd): worktree measurement git call runs in-process",
    },
    Allowed {
        file: "src/worktrees.rs",
        code: "match tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): in-process worktree helper; supervised close/delete/\
                 cancel paths route through `target_worktrees` (`OsUserShell`)",
    },
    Allowed {
        file: "src/worktrees.rs",
        code: "let out = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): in-process worktree helper, as above",
    },
    Allowed {
        file: "src/worktrees.rs",
        code: "let status = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): in-process worktree helper, as above",
    },
    Allowed {
        file: "src/worktree_sync.rs",
        code: "tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): in-process git status/sync helper; supervised close \
                 preview routes through `worktree_loss::read_target_worktree_loss` (`OsUserShell`)",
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
}

fn is_a_test_file(line: &ProductionLine) -> bool {
    line.file.components().any(|c| c.as_os_str() == "tests")
        || line
            .file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name == "tests.rs" || name == "test_util.rs" || name.ends_with("_tests.rs")
            })
}

fn the_guarded_lines() -> Vec<ProductionLine> {
    production_code_in(Path::new(env!("CARGO_MANIFEST_DIR")))
        .into_iter()
        .filter(|line| !is_a_test_file(line) && guarded(line))
        .collect()
}

#[test]
fn no_user_session_process_is_built_by_this_daemon_outside_the_allowed_sites() {
    let unexplained: Vec<String> = the_guarded_lines()
        .iter()
        .filter(|line| !is_allowed(line))
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        unexplained,
        Vec::<String>::new(),
        "route user-repository commands through OsUserShell / the spawn backend, or record an \
         explicit reason in ALLOWED"
    );
}

#[test]
fn every_allowed_site_is_still_there() {
    let lines = the_guarded_lines();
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
