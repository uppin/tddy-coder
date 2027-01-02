//! Acceptance: `tddy-askpass` is shipped and built everywhere its sibling helpers are.
//!
//! The daemon resolves the helper as a sibling of its own executable and then as a bare name on
//! `PATH`, with no existence check — so a list that forgot it is not a build error, it is a clone
//! that cannot ask for a passphrase. `dev_runtime_binaries.rs` already checks that the `dev` set
//! agrees with `install`; that passes just as well when *neither* names the helper, which is why
//! the helper is pinned by name here.
//!
//! Feature: docs/ft/daemon/clone-ssh-passphrase.md

use std::path::PathBuf;

use tddy_e2e_scripts::dev_script_contract::{
    in_binary_set, read_repo_file, release_builds, shell_code_lines, BINARIES_TABLE, DEV_SET,
};

const HELPER: &str = "tddy-askpass";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn the_script(name: &str) -> String {
    read_repo_file(&repo_root(), name)
}

/// The line of `script` that declares `list`, e.g. `DESKTOP_BINARIES=(...)`.
fn the_declaration_of<'a>(script: &'a str, list: &str) -> &'a str {
    script
        .lines()
        .find(|line| line.trim_start().starts_with(&format!("{list}=(")))
        .unwrap_or_else(|| panic!("no `{list}=(…)` line found"))
}

#[test]
fn install_ships_the_helper_beside_the_daemon_in_both_deployments() {
    // Given the install script
    let install = the_script("install");

    // Then the systemd deployment and the desktop deployment both ship it
    assert!(
        the_declaration_of(&install, "INSTALLED_BINARIES").contains(HELPER),
        "`./install --systemd` does not ship {HELPER}"
    );
    assert!(
        the_declaration_of(&install, "DESKTOP_BINARIES").contains(HELPER),
        "`./install --desktop` does not ship {HELPER}"
    );
}

#[test]
fn release_builds_the_helper() {
    assert!(
        release_builds(&repo_root(), HELPER),
        "`./release` does not build {HELPER}, so there is nothing for install to ship"
    );
}

#[test]
fn publish_packages_the_helper_into_the_deb() {
    // Given the packaging site — since #1115 the .deb is built by scripts/package-deb.sh, which
    // derives the shipped set from ./install's INSTALLED_BINARIES, so the helper ships exactly
    // when install names it (`install_ships_the_helper_beside_the_daemon` pins that by name) —
    // and publish.sh, which hands its packaging to that shared script.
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
fn a_dev_run_built_with_the_build_flag_has_the_helper() {
    assert!(
        in_binary_set(&the_script(BINARIES_TABLE), HELPER, DEV_SET),
        "`web-dev --build` and `desktop-dev --build` would not build {HELPER}"
    );
}

#[test]
fn the_test_runner_builds_the_helper_before_the_suites_that_spawn_it() {
    // The suites that spawn the helper live in packages that do not own it. `./test` builds no
    // binary of its own: each suite's Bazel target declares the helper in `test_bins`, so Bazel
    // builds it, fresh, before the suite runs.
    for package in [
        "tddy-agent-launch",
        "tddy-agent-launch/whole/wiring-tests",
        "tddy-daemon",
    ] {
        let build_file = the_script(&format!("packages/{package}/BUILD.bazel"));
        assert!(
            shell_code_lines(&build_file)
                .iter()
                .any(|line| line.starts_with(&format!("\"{HELPER}\": \"//packages/{HELPER}:"))),
            "packages/{package}/BUILD.bazel does not declare {HELPER} in `test_bins`; its suites \
             would run against a missing helper"
        );
    }
    assert!(
        shell_code_lines(&the_script("test"))
            .iter()
            .any(|line| line.contains("scripts/bazel-test.sh")),
        "`./test` no longer runs the suites through Bazel, which is what builds {HELPER} for them"
    );
}
