//! Spawn guard over `tddy-tool-engine` production code: every in-process `Command::new` /
//! `CommandBuilder::new` / `.spawn_command` / `git_command` / `GitProgram` command site must be explicitly accounted for
//! here so no new daemon-side spawn against a user's workspace slips in unnoticed on supervised
//! hosts.

use std::path::Path;

use tddy_fs_testing::{production_code_in, ProductionLine};

const LOCAL_PROCESS: [&str; 6] = [
    "Command::new(",
    "CommandBuilder::new(",
    ".spawn_command(",
    "git_command(",
    ".command()",
    ".tokio_command()",
];

struct Allowed {
    file: &'static str,
    code: &'static str,
    reason: &'static str,
}

const ALLOWED: &[Allowed] = &[
    Allowed {
        file: "src/contained_shell.rs",
        code: "let mut spawn = tokio::process::Command::new(program);",
        reason: "LocalShell command execution: only selected when unsupervised or same-user; \
                 supervised cross-user workspace tool calls route through \
                 RemoteShell::over(OsUserShell, worktree) in tddy-session-lifecycle",
    },
    Allowed {
        file: "src/project_home_diff.rs",
        code: ".tokio_command()",
        reason: "known debt (tddy-userd): project-home diff reads git in-process",
    },
    Allowed {
        file: "src/shell.rs",
        code: "std::process::Command::new(\"true\")",
        reason: "non-Unix synthetic ExitStatus helper in exec_output_to_process_output (does not \
                 touch user files or repositories)",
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
        "route user-workspace commands through RemoteShell / OsUserShell, or record an explicit \
         reason in ALLOWED"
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
