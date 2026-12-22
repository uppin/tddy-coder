//! Spawn guard over `tddy-work-queue` production code: every in-process `Command::new` /
//! `CommandBuilder::new` / `.spawn_command` / `git_command` site must be explicitly accounted for
//! here so no new daemon-side spawn against a user's repository slips in unnoticed on supervised
//! hosts.

use std::path::Path;

use tddy_fs::testing::{production_code_in, ProductionLine};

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
        file: "src/chain_health_reads.rs",
        code: "let out = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): PR-stack chain health git read runs in-process",
    },
    Allowed {
        file: "src/commit_flow.rs",
        code: "tddy_git::remote_git_command(&self.repo_dir, &tddy_git::GitRemoteSshEnv::ambient())",
        reason: "known debt (tddy-userd): PR-stack commit-flow remote git call runs in-process",
    },
    Allowed {
        file: "src/commit_flow.rs",
        code: "tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): PR-stack commit-flow git operation runs in-process",
    },
    Allowed {
        file: "src/git_ops.rs",
        code: "tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): PR-stack git operation runs in-process",
    },
    Allowed {
        file: "src/git_ops.rs",
        code:
            "let mut cmd = tddy_git::remote_git_command(dir, &tddy_git::GitRemoteSshEnv::ambient())",
        reason: "known debt (tddy-userd): PR-stack remote git operation runs in-process",
    },
    Allowed {
        file: "src/item_ops/repoint.rs",
        code: "let expected_sha = tddy_git_exec::git_command()",
        reason: "known debt (tddy-userd): PR-stack repoint git read runs in-process",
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
