//! Installing a host's cached launch scripts on that host through the roster
//! (#host-launch 2/5): the install reaches the host's shell, the probe's output comes back,
//! and the roster records which exact bodies are installed — only on full success.
//!
//! Feature: `docs/dev/1-WIP/2026-12-13-host-launch-install-probe-prd.md`

mod support;

use pretty_assertions::assert_eq;
use support::*;
use tddy_host_roster_api::api::roster_values::RosterHostKind;
use tddy_remote_shell_testing::{ExecOutput, ShellCall};

fn a_world_with_build_box() -> ARoster {
    a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(BUILD_BOX, RosterHostKind::Ssh, SESSION)],
        ),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default(),
    )
}

fn a_shell_that_installs_and_probes(
    world: &ARoster,
    host_id: &str,
) -> tddy_remote_shell_testing::InMemoryShell {
    let shell = world.shells.shell(host_id);
    shell.answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::succeeded("probe ok: bash tmux git"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });
    shell
}

async fn a_cached_script(world: &ARoster, name: &str, body: &str) {
    world
        .roster()
        .put_launch_script(&ada(), SESSION, BUILD_BOX, name, body)
        .await
        .expect("the script is cached");
}

#[tokio::test]
async fn an_install_reaches_the_hosts_shell_and_records_each_script_installed() {
    // Given a roster host with two cached scripts and a shell that accepts them
    let world = a_world_with_build_box();
    a_cached_script(&world, "tddy-start-session", "#!/bin/bash\necho start").await;
    a_cached_script(&world, "extra.sh", "#!/bin/bash\necho extra").await;
    a_shell_that_installs_and_probes(&world, BUILD_BOX);

    // When the set is installed through the roster
    let roster = world.roster();
    let (installed, probe_output) = roster
        .install_launch_scripts(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the install succeeds");

    // Then both scripts went out on their install commands, the probe ran last,
    // and the roster reads each exact body installed
    assert_eq!(installed.len(), 2);
    assert_eq!(probe_output, "probe ok: bash tmux git");
    let set = roster
        .launch_script_set(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the set is read");
    assert!(set.scripts.iter().all(|s| s.is_installed()), "{set:?}");
    let commands: Vec<String> = world
        .shells
        .shell(BUILD_BOX)
        .calls()
        .iter()
        .filter_map(|call| match call {
            ShellCall::Exec(request) => Some(request.command.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(commands.len(), 3);
    assert!(
        commands.last().expect("a probe ran").contains("--probe"),
        "{commands:?}"
    );
}

#[tokio::test]
async fn a_successful_install_answers_every_script_installed_with_its_recorded_hash() {
    // Given a roster host with two cached scripts and a shell that accepts every write
    // and the probe
    let world = a_world_with_build_box();
    a_cached_script(&world, "tddy-start-session", "#!/bin/bash\necho start").await;
    a_cached_script(&world, "extra.sh", "#!/bin/bash\necho extra").await;
    a_shell_that_installs_and_probes(&world, BUILD_BOX);

    // When the set is installed through the roster
    let (installed, _probe_output) = world
        .roster()
        .install_launch_scripts(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the install succeeds");

    // Then the answer itself carries each script installed, with the hash it recorded
    assert_eq!(installed.len(), 2);
    assert!(installed.iter().all(|s| s.is_installed()), "{installed:?}");
    for script in &installed {
        assert_eq!(
            script.installed_sha256.as_deref(),
            Some(script.sha256.as_str())
        );
    }
}

#[tokio::test]
async fn an_install_for_a_host_off_the_roster_is_refused_before_any_shell() {
    // Given a roster whose session holds no such host
    let world = a_world_with_build_box();
    let roster = world.roster();

    // When the install is asked for
    let install = roster
        .install_launch_scripts(&ada(), SESSION, "laptop/ssh/elsewhere")
        .await;

    // Then it is refused naming the host, and no shell was made
    let error = format!("{:?}", install.expect_err("off the roster"));
    assert!(error.contains("laptop/ssh/elsewhere"), "{error}");
    assert!(
        world.shells.shells.lock().unwrap().is_empty(),
        "no shell was resolved"
    );
}

#[tokio::test]
async fn a_failed_probe_fails_the_install_and_records_nothing() {
    // Given a cached script and a shell whose probe exits non-zero
    let world = a_world_with_build_box();
    a_cached_script(&world, "tddy-start-session", "x").await;
    world.shells.shell(BUILD_BOX).answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::exited(3, "probe: tmux is missing"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });

    // When the set is installed through the roster
    let roster = world.roster();
    let install = roster
        .install_launch_scripts(&ada(), SESSION, BUILD_BOX)
        .await;

    // Then the install fails carrying the probe's own words, and the script still
    // reads not-installed
    let error = format!("{:?}", install.expect_err("the probe failed"));
    assert!(error.contains("tmux is missing"), "{error}");
    let set = roster
        .launch_script_set(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the set is read");
    assert!(!set.scripts[0].is_installed(), "{set:?}");
}

#[tokio::test]
async fn a_probe_through_the_roster_runs_only_the_probe() {
    // Given a roster host with a shell that probes clean
    let world = a_world_with_build_box();
    a_cached_script(&world, "tddy-start-session", "x").await;
    a_shell_that_installs_and_probes(&world, BUILD_BOX);

    // When only the probe runs through the roster
    let output = world
        .roster()
        .probe_launch_scripts(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the probe succeeds");

    // Then exactly one call was made, the probe, and nothing was recorded
    assert_eq!(output, "probe ok: bash tmux git");
    let calls = world.shells.shell(BUILD_BOX).calls();
    assert_eq!(calls.len(), 1);
    assert!(
        matches!(&calls[0], ShellCall::Exec(request) if request.command.contains("--probe")),
        "{calls:?}"
    );
}

#[tokio::test]
async fn a_probe_for_a_host_off_the_roster_is_refused() {
    // Given a roster whose session holds no such host
    let world = a_world_with_build_box();

    // When the probe is asked for
    let probe = world
        .roster()
        .probe_launch_scripts(&ada(), SESSION, "laptop/ssh/elsewhere")
        .await;

    // Then it is refused naming the host
    let error = format!("{:?}", probe.expect_err("off the roster"));
    assert!(error.contains("laptop/ssh/elsewhere"), "{error}");
}
