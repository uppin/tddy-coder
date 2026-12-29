//! Acceptance: the three scripts that put binaries on a host must ship `tddy-sandbox-runner`.
//!
//! Changeset: `docs/dev/changesets/`, 2026-08-30 workspace tool sandbox.
//!
//! Every jail this project spawns runs `tddy-sandbox-runner` inside itself — the sandboxed
//! `claude-cli` and `cursor-cli` sessions today, and the workspace tool jail this changeset adds.
//! A runner that `./release` does not build, or that `./install` or `publish.sh` leaves behind, is
//! invisible on a developer checkout, because `target/debug/tddy-sandbox-runner` is always there and
//! `sandbox_session::resolve_sandbox_runner_path` finds it as a sibling of `current_exe()`. On a
//! freshly installed host that fallback resolves to the bare name `"tddy-sandbox-runner"`, and the
//! first sandboxed start fails on a missing executable.
//!
//! `vm_workspace_tool_sandbox_acceptance.rs` asserts the same thing against a real guest, but it is
//! `#[ignore]`d and boots QEMU. These are the checks that run on every change: seconds, no VM.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tddy_e2e_scripts::dev_script_contract::{release_builds, shell_code_lines};

/// The binary under discussion.
const RUNNER: &str = "tddy-sandbox-runner";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn read_script(name: &str) -> String {
    let path = repo_root().join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// ./release — the runner has to be built before anything can ship it
// ---------------------------------------------------------------------------

/// `./install --build` and `publish.sh --build` both delegate here, so a runner missing from the
/// `release` set is a runner missing from every downstream artifact.
#[test]
fn the_release_script_builds_the_sandbox_runner_every_jail_spawns() {
    // Given
    let repo = repo_root();

    // When
    let builds_runner = release_builds(&repo, RUNNER);

    // Then
    assert!(
        builds_runner,
        "`./release` must build {RUNNER}: every sandboxed session spawns it inside its jail, \
         and nothing downstream can ship a binary that was never built."
    );
}

// ---------------------------------------------------------------------------
// ./install — a functional run, not a grep
// ---------------------------------------------------------------------------

/// The binaries a real `install --systemd` run is given to copy. Deliberately the full set plus
/// the runner: an install that silently skipped an unexpected file would pass a narrower fixture.
const RELEASE_BINARIES: &[&str] = &[
    "tddy-supervisor",
    "tddy-daemon",
    "tddy-coder",
    "tddy-tools",
    "tddy-remote-git-repo",
    // `install` requires it beside the daemon, like the other helpers it execs.
    "tddy-askpass",
    "tddy-session-sync",
    RUNNER,
    // Spawned by the daemon as a sibling of its own executable, exactly like the runner, so
    // `install` pre-flights it too and a fixture without it never reaches the assertion below.
    "tddy-index-daemon",
    // The iOS Simulator screen-sharing bridge, resolved beside the daemon; `install` requires it.
    "tddy-ios-emulator",
    // The clone helper a supervised daemon runs as the session user; `install` requires it
    // beside the daemon for the same sibling-resolution reason.
    "tddy-git-clone",
];

fn copy_install_tree(dest: &Path) {
    fs::create_dir_all(dest).unwrap();
    let src = repo_root().join("install");
    let dst = dest.join("install");
    fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy install: {e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dst).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dst, perms).unwrap();
    }
    for template in ["daemon.yaml.production", "supervisor.yaml.production"] {
        fs::copy(repo_root().join(template), dest.join(template))
            .unwrap_or_else(|e| panic!("copy {template}: {e}"));
    }
    let dist = dest.join("packages").join("tddy-web").join("dist");
    fs::create_dir_all(&dist).unwrap();
    fs::write(dist.join("index.html"), "<!DOCTYPE html><html></html>\n").unwrap();
}

fn write_fake_release_binaries(root: &Path) {
    let rel = root.join("target").join("release");
    fs::create_dir_all(&rel).unwrap();
    for name in RELEASE_BINARIES {
        let p = rel.join(name);
        fs::write(&p, b"fake-binary\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&p).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&p, perms).unwrap();
        }
    }
}

/// `resolve_sandbox_runner_path` looks for the runner beside the daemon before falling back to a
/// bare name, so "installed" means "in the same bin dir as `tddy-daemon`" — which is what this
/// asserts rather than merely "somewhere on the box".
#[test]
fn the_install_script_puts_the_sandbox_runner_beside_the_daemon() {
    // Given a checkout with every release binary built, and an install run pointed at temp dirs
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    copy_install_tree(root);
    write_fake_release_binaries(root);
    let bin_dir = root.join("custom-bin");

    // When
    let status = Command::new("bash")
        .current_dir(root)
        .env("PATH", tddy_e2e_scripts::path_without_relative_entries())
        .arg(root.join("install"))
        .arg("--systemd")
        // The fixture stages this checkout's fake build, which is what --from-build installs.
        .arg("--from-build")
        .env("INSTALL_NO_SYSTEMCTL", "1")
        .env("INSTALL_BIN_DIR", &bin_dir)
        .env("INSTALL_CONFIG_DIR", root.join("custom-etc"))
        .env("INSTALL_SYSTEMD_DIR", root.join("custom-systemd"))
        // Without this the script defaults to /usr/local/share and the run dies on permissions
        // rather than on anything this test is about.
        .env("INSTALL_WEB_BUNDLE_DIR", root.join("custom-web"))
        .status()
        .unwrap_or_else(|e| panic!("spawn install: {e}"));

    // Then
    assert!(status.success(), "install must succeed; got {status:?}");
    assert!(
        bin_dir.join("tddy-daemon").is_file(),
        "the fixture itself must be sound: the daemon should have been installed"
    );
    assert!(
        bin_dir.join(RUNNER).is_file(),
        "`./install` must ship {RUNNER} beside tddy-daemon in {}: the daemon spawns it inside \
         every jail, and resolves it as a sibling of its own executable. Installed: {:?}",
        bin_dir.display(),
        fs::read_dir(&bin_dir)
            .map(|d| d
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>())
            .unwrap_or_default()
    );
}

// ---------------------------------------------------------------------------
// publish.sh — the .deb an operator actually installs from
// ---------------------------------------------------------------------------

/// The apt package is how a host gets the stack without a checkout, so a runner missing here is
/// the same broken start with no local build to mask it.
#[test]
fn the_publish_script_packages_the_sandbox_runner_into_the_deb() {
    // Given the packaging site — since #1115 the .deb is built by scripts/package-deb.sh, which
    // derives the shipped set from ./install's INSTALLED_BINARIES (so the runner ships exactly
    // when install names it, which `the_install_script_puts_the_sandbox_runner_beside_the_daemon`
    // pins), verifies
    // every binary is present before staging anything, and installs into /usr/bin — and
    // publish.sh, which hands its packaging to that shared script.
    let packaging = read_script("scripts/package-deb.sh");
    let publish = read_script("publish.sh");
    let packaging_code = shell_code_lines(&packaging);
    let publish_code = shell_code_lines(&publish);

    // When — every part of the chain: the set is derived, not restated; a missing binary is an
    // error naming it; the staged binary lands in the package's /usr/bin; publish.sh delegates.
    let derives = packaging_code
        .iter()
        .any(|line| line.contains("INSTALLED_BINARIES"));
    let verifies = packaging_code
        .iter()
        .any(|line| line.contains("missing input"));
    let staged = packaging_code.iter().any(|line| line.contains("/usr/bin"));
    let delegates = publish_code
        .iter()
        .any(|line| line.contains("scripts/package-deb.sh"));

    // Then
    assert!(
        derives && verifies && staged && delegates,
        "the .deb packaging must ship {RUNNER}: every sandboxed session spawns it, and the .deb \
         is how a host without a checkout gets the stack — package-deb.sh must derive the set \
         from install's INSTALLED_BINARIES, verify every binary before staging, install into \
         /usr/bin, and publish.sh must call it"
    );
}
