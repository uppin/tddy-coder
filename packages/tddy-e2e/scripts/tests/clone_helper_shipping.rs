//! Acceptance: `tddy-git-clone`, the clone helper a supervised daemon runs as the session user
//! (`#agent-tools` 32/32), is built and shipped beside the daemon everywhere its sibling helpers are.
//!
//! The daemon resolves it as a sibling of its own executable, so a list that forgot it is not a
//! build error — it is a supervised host that cannot clone. Not in `./install --desktop`: Tddy
//! Desktop runs no supervisor.
//!
//! Feature: docs/ft/supervisor/1-WIP/PRD-2026-11-07-supervisor-agent-agnostic.md

use std::path::PathBuf;

use tddy_e2e_scripts::dev_script_contract::{
    in_binary_set, read_repo_file, release_builds, shell_code_lines, BINARIES_TABLE, DEV_SET,
};

const HELPER: &str = "tddy-git-clone";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn the_script(name: &str) -> String {
    read_repo_file(&repo_root(), name)
}

#[test]
fn install_ships_the_clone_helper_beside_the_daemon() {
    let install = the_script("install");
    let installed = install
        .lines()
        .find(|line| line.trim_start().starts_with("INSTALLED_BINARIES=("))
        .expect("an `INSTALLED_BINARIES=(…)` line");
    assert!(
        installed.contains(HELPER),
        "`./install --systemd` does not ship {HELPER} beside tddy-daemon"
    );
}

#[test]
fn release_builds_the_clone_helper() {
    assert!(
        release_builds(&repo_root(), HELPER),
        "`./release` does not build {HELPER}, so there is nothing for install to ship"
    );
}

#[test]
fn publish_packages_the_clone_helper_into_the_deb() {
    // Given the packaging site — since #1115 the .deb is built by scripts/package-deb.sh, which
    // derives the shipped set from ./install's INSTALLED_BINARIES, so the helper ships exactly
    // when install names it (`install_ships_the_clone_helper_beside_the_daemon` pins that by
    // name) — and publish.sh, which hands its packaging to that shared script.
    let packaging = the_script("scripts/package-deb.sh");
    let publish = the_script("publish.sh");

    // Then the .deb's binary set is derived, not restated, and lands in /usr/bin
    let packaging_code = shell_code_lines(&packaging);
    assert!(
        packaging_code
            .iter()
            .any(|line| line.contains("INSTALLED_BINARIES")),
        "`scripts/package-deb.sh` does not read the shipped set from install's INSTALLED_BINARIES"
    );
    assert!(
        packaging_code.iter().any(|line| line.contains("/usr/bin")),
        "`scripts/package-deb.sh` does not stage the binaries into /usr/bin"
    );
    let publish_code = shell_code_lines(&publish);
    assert!(
        publish_code
            .iter()
            .any(|line| line.contains("scripts/package-deb.sh")),
        "`./publish.sh` no longer calls the shared packaging script"
    );
}

#[test]
fn a_dev_run_built_with_the_build_flag_has_the_clone_helper() {
    assert!(
        in_binary_set(&the_script(BINARIES_TABLE), HELPER, DEV_SET),
        "`web-dev --build` and `desktop-dev --build` would not build {HELPER}"
    );
}
