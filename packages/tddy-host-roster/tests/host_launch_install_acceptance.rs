//! Installing a host's launch scripts on that host and probing them there
//! (#host-launch 2/5): bodies land in ~/.tddy/bin, the probe is dry, and the roster
//! records which exact body is installed in the tddy home's host-level store. Feature:
//! docs/dev/1-WIP/2026-12-13-host-launch-install-probe-prd.md

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_host_roster::{install_launch_scripts, probe_launch_scripts, LaunchScriptStore};
use tddy_host_roster_api::api::launch_scripts::{HostLaunchScript, HostLaunchScriptSet};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell, ShellCall};

fn a_script(name: &str, body: &str) -> HostLaunchScript {
    HostLaunchScript {
        name: name.to_string(),
        body: body.to_string(),
        sha256: tddy_host_roster_scripts::launch_script_sha256(body),
        updated_unix_ms: 1,
        installed_sha256: None,
    }
}

fn a_set(scripts: Vec<HostLaunchScript>) -> HostLaunchScriptSet {
    HostLaunchScriptSet {
        host_id: "host-a".to_string(),
        scripts,
    }
}

/// A shell that installs anything and probes clean, recording its calls.
fn a_shell_that_installs_and_probes() -> InMemoryShell {
    let shell = InMemoryShell::new("target");
    shell.answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::succeeded("probe ok: bash tmux git"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });
    shell
}

fn exec_commands(shell: &InMemoryShell) -> Vec<String> {
    shell
        .calls()
        .iter()
        .filter_map(|call| match call {
            ShellCall::Exec(request) => Some(request.command.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_install_writes_each_script_to_the_launch_bin_and_returns_the_probe_output() {
    // Given a host with two cached scripts and a shell that accepts them
    let shell = a_shell_that_installs_and_probes();
    let set = a_set(vec![
        a_script("tddy-start-session", "#!/bin/bash\necho start"),
        a_script("extra.sh", "#!/bin/bash\necho extra"),
    ]);

    // When the set is installed
    let outcome = install_launch_scripts(&shell, &set)
        .await
        .expect("the install succeeds");

    // Then both bodies crossed as stdin of their install commands, the probe ran
    // last, and its output is the install's answer
    assert_eq!(outcome.probe_output, "probe ok: bash tmux git");
    assert_eq!(outcome.installed.len(), 2);
    let calls = shell.calls();
    let stdins: Vec<Vec<u8>> = calls
        .iter()
        .filter_map(|call| match call {
            ShellCall::Exec(request) => request.stdin.clone(),
            _ => None,
        })
        .collect();
    assert!(
        stdins.iter().any(|s| s == b"#!/bin/bash\necho start"),
        "{stdins:?}"
    );
    assert!(
        stdins.iter().any(|s| s == b"#!/bin/bash\necho extra"),
        "{stdins:?}"
    );
    let commands = exec_commands(&shell);
    assert!(
        commands.iter().all(|c| c.contains("~/.tddy/bin/")),
        "{commands:?}"
    );
    assert!(
        commands.last().expect("a probe ran").contains("--probe"),
        "{commands:?}"
    );
}

#[tokio::test]
async fn an_install_with_no_cached_scripts_fails_and_makes_no_remote_call() {
    // Given a host with no cached scripts
    let shell = a_shell_that_installs_and_probes();

    // When an install is asked for
    let install = install_launch_scripts(&shell, &a_set(vec![])).await;

    // Then it fails and the target was never contacted
    assert!(install.is_err(), "{install:?}");
    assert!(shell.calls().is_empty(), "{:?}", shell.calls());
}

#[tokio::test]
async fn a_failed_probe_fails_the_install_and_names_what_the_probe_said() {
    // Given a shell whose probe exits non-zero
    let shell = InMemoryShell::new("target");
    shell.answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::exited(3, "probe: tmux is missing"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });

    // When the set is installed
    let install =
        install_launch_scripts(&shell, &a_set(vec![a_script("tddy-start-session", "x")])).await;

    // Then the install fails carrying the probe's own words
    let error = format!("{:?}", install.expect_err("the install must fail"));
    assert!(error.contains("tmux is missing"), "{error}");
}

#[tokio::test]
async fn a_probe_alone_runs_only_the_probe_and_writes_nothing() {
    // Given an installed host
    let shell = a_shell_that_installs_and_probes();

    // When only the probe runs
    let output = probe_launch_scripts(&shell)
        .await
        .expect("the probe succeeds");

    // Then exactly one call was made, the probe, and it started nothing
    assert_eq!(output, "probe ok: bash tmux git");
    let commands = exec_commands(&shell);
    assert_eq!(commands.len(), 1);
    assert!(commands[0].contains("--probe"), "{commands:?}");
}

#[test]
fn recording_an_install_marks_that_exact_body_installed_and_a_new_put_clears_it() {
    // Given a cached script that was never installed
    let dir = tempfile::tempdir().expect("a tddy home");
    let store = LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs));
    let tddy_home = dir.path();
    let stored = store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "body-one", 1)
        .expect("the script is put");
    assert!(!stored.is_installed());

    // When its installation is recorded
    store
        .record_installed_launch_script(tddy_home, "host-a", "tddy-start-session", &stored.sha256)
        .expect("the install is recorded");

    // Then that exact body reads installed
    let set = store
        .launch_scripts(tddy_home, "host-a")
        .expect("the set is read");
    assert!(set.scripts[0].is_installed(), "{set:?}");

    // And when a new body is put under the same name, it no longer reads installed
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "body-two", 2)
        .expect("the new body is put");
    let set = store
        .launch_scripts(tddy_home, "host-a")
        .expect("the set is read");
    assert!(!set.scripts[0].is_installed(), "{set:?}");
}
