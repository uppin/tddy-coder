//! How the daemon decides where privileged work goes. What happens when the supervisor it was told
//! about is not there is dialled for real, in `whole/wiring-tests`.
//!
//! The decision follows how the daemon was started: `tddy-supervisor` tells a managed service its
//! socket in `TDDY_SUPERVISOR_SOCKET`; anything else — the desktop app, `./install --user`, a
//! daemon run by hand — forks its own spawn worker. There is no config switch to drift from that.
//!
//! Feature docs: docs/ft/daemon/systemd-install.md

use std::ffi::OsString;
use std::path::PathBuf;

use tddy_spawn::supervisor_client::SpawnBackendChoice;

fn an_environment_with(
    name: &'static str,
    value: &'static str,
) -> impl Fn(&str) -> Option<OsString> {
    move |asked| (asked == name).then(|| OsString::from(value))
}

fn an_empty_environment(_: &str) -> Option<OsString> {
    None
}

#[test]
fn a_daemon_told_of_a_supervisor_spawns_through_it() {
    // When
    let choice = SpawnBackendChoice::from_environment(an_environment_with(
        "TDDY_SUPERVISOR_SOCKET",
        "/run/tddy-supervisor.sock",
    ));

    // Then
    assert_eq!(
        choice,
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from("/run/tddy-supervisor.sock")
        }
    );
}

#[test]
fn a_daemon_not_told_of_a_supervisor_forks_its_own_worker() {
    assert_eq!(
        SpawnBackendChoice::from_environment(an_empty_environment),
        SpawnBackendChoice::ForkedWorker
    );
}

#[test]
fn a_supervised_daemon_consumes_the_socket_variable_so_its_own_children_do_not_inherit_it() {
    // When
    let adopted = SpawnBackendChoice::adopt_from_environment(an_environment_with(
        "TDDY_SUPERVISOR_SOCKET",
        "/run/tddy-supervisor.sock",
    ));

    // Then
    assert_eq!(
        adopted.choice,
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from("/run/tddy-supervisor.sock")
        }
    );
    assert_eq!(adopted.consumed_env, vec!["TDDY_SUPERVISOR_SOCKET"]);
}

#[test]
fn an_unsupervised_daemon_consumes_nothing_from_its_environment() {
    let adopted = SpawnBackendChoice::adopt_from_environment(an_empty_environment);

    assert_eq!(adopted.choice, SpawnBackendChoice::ForkedWorker);
    assert!(adopted.consumed_env.is_empty());
}
