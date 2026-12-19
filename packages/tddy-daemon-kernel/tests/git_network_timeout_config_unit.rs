//! `git.network_timeout_secs` in daemon.yaml: how long a daemon-run remote `git` operation may run
//! before it is killed (`#deaf-peer` 1/5).

use std::time::Duration;

use tddy_daemon_kernel::config::DaemonConfig;

fn parsed(yaml: &str) -> DaemonConfig {
    serde_yaml::from_str(yaml).expect("daemon config parses")
}

#[test]
fn a_git_section_without_a_network_timeout_bounds_remote_git_at_300_s() {
    // Given a git section that names only an ssh command
    let config = parsed("git:\n  ssh_command: /usr/bin/ssh\n");

    // When the daemon reads its remote-git bound
    let bound = config.git_network_timeout();

    // Then it is the five-minute default
    assert_eq!(bound, Duration::from_secs(300));
}

#[test]
fn no_git_section_bounds_remote_git_at_300_s() {
    assert_eq!(
        parsed("listen:\n  web_port: 8899\n").git_network_timeout(),
        Duration::from_secs(300)
    );
}

#[test]
fn the_network_timeout_is_read_from_daemon_yaml() {
    // Given an operator who allows remote git two minutes
    let config = parsed("git:\n  network_timeout_secs: 120\n");

    // When the daemon reads its remote-git bound
    let bound = config.git_network_timeout();

    // Then it is what daemon.yaml says
    assert_eq!(bound, Duration::from_secs(120));
}
