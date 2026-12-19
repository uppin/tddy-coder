//! The agent's `PATH` in a one-call start (#host-launch 5/5): the start script exports every
//! manifest value verbatim, so the `PATH` a manifest carries must be one the target can use as it
//! is. An agent with no hook shim leaves `PATH` to the script, which builds
//! `<worktree>/.tddy/bin:$HOME/.tddy/bin:<login PATH>` on the target; a hooked agent carries its
//! shim's directory before a concrete `PATH`.
//!
//! The target is this machine running the shipped Coder example, with a stand-in `tmux` on the
//! login's `PATH` that records the `PATH` the agent would start with.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;

use pretty_assertions::assert_eq;
use tddy_agent_launch::launch_manifest::{frame_manifest, place_agent_path, LaunchManifest};
use tddy_agent_launch::shim_install::ShimInstall;

/// A manifest for `worktree` whose environment is `environment`.
fn a_manifest(worktree: &std::path::Path, environment: BTreeMap<String, String>) -> LaunchManifest {
    LaunchManifest {
        session_id: "session-1".to_string(),
        worktree_path: worktree.to_string_lossy().into_owned(),
        files: vec![],
        agent_argv: vec!["agent".to_string()],
        environment,
        expected_script_sha256: "abc123".to_string(),
        worktree_scripts: vec![],
    }
}

/// What the shipped example made of `manifest` on a login whose `PATH` holds only a directory with
/// a stand-in `tmux` and the system's own: whether it succeeded, its stderr, the `PATH` the agent's
/// tmux session was started under, and the login's directories.
struct ExampleRun {
    succeeded: bool,
    stderr: String,
    agent_path: Option<String>,
    login_bin: String,
    home: String,
}

fn the_shipped_example_runs(build: impl FnOnce(&std::path::Path) -> LaunchManifest) -> ExampleRun {
    let dir = tempfile::tempdir().expect("a scratch target");
    let root = std::fs::canonicalize(dir.path()).expect("it resolves");
    let home = root.join("home");
    std::fs::create_dir_all(home.join(".tddy")).expect("the login's tddy home");
    let worktree = root.join("tree");
    std::fs::create_dir_all(&worktree).expect("the worktree");
    let bin = root.join("login-bin");
    std::fs::create_dir_all(&bin).expect("the login's bin");
    let seen = root.join("agent-path");
    let tmux = bin.join("tmux");
    std::fs::write(
        &tmux,
        format!(
            "#!/bin/bash\nprintf '%s' \"$PATH\" > '{}'\necho 4242\n",
            seen.display()
        ),
    )
    .expect("the stand-in tmux is written");
    std::fs::set_permissions(&tmux, std::fs::Permissions::from_mode(0o755))
        .expect("it is executable");
    let script = root.join("tddy-start-session");
    std::fs::write(
        &script,
        tddy_host_roster::example_launch_script(tddy_host_roster::RosterHostKind::Coder)
            .expect("a Coder example"),
    )
    .expect("the example is installed");
    let login_path = format!("{}:/usr/bin:/bin", bin.display());

    let mut child = std::process::Command::new("/bin/bash")
        .arg(&script)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", &login_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the example runs");
    child
        .stdin
        .as_mut()
        .expect("stdin is piped")
        .write_all(&frame_manifest(&build(&worktree)))
        .expect("the manifest is sent");
    let output = child.wait_with_output().expect("the example finishes");
    ExampleRun {
        succeeded: output.status.success(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        agent_path: std::fs::read_to_string(&seen).ok(),
        login_bin: bin.display().to_string(),
        home: home.display().to_string(),
    }
}

#[test]
fn an_agent_without_a_hook_shim_starts_on_the_logins_path_behind_the_two_tddy_bins() {
    // Given the manifest of an agent with no hook shim, its PATH placed as a start places it
    let run = the_shipped_example_runs(|worktree| {
        let mut environment = BTreeMap::from([("TDDY_SESSION".to_string(), "s".to_string())]);
        place_agent_path(&mut environment, None);
        a_manifest(worktree, environment)
    });

    // Then the script found the login's tmux, and the agent's PATH is the worktree bin, the
    // host bin, then the login's own — nothing left unexpanded
    assert!(run.succeeded, "the example failed: {}", run.stderr);
    let path = run
        .agent_path
        .expect("the agent's tmux session was started");
    let entries: Vec<&str> = path.split(':').collect();
    assert!(
        entries[0].ends_with("/tree/.tddy/bin"),
        "the worktree bin leads: {path}"
    );
    assert_eq!(entries[1], format!("{}/.tddy/bin", run.home), "{path}");
    assert_eq!(entries[2], run.login_bin, "{path}");
    assert!(
        !path.contains('$') && !path.contains('~'),
        "nothing is left unexpanded: {path}"
    );
}

#[test]
fn a_hooked_agent_carries_its_shim_before_the_targets_own_path() {
    // Given a hook shim installed on a target whose login PATH the install reported
    let shim = ShimInstall {
        shim_dir: "/home/coder/work/tree/.tddy/shim".to_string(),
        target_path: "/usr/local/bin:/usr/bin:/bin".to_string(),
    };
    let mut environment = BTreeMap::new();

    // When the agent's PATH is placed
    place_agent_path(&mut environment, Some(&shim));

    // Then the shim's directory leads a concrete PATH
    assert_eq!(
        environment.get("PATH").map(String::as_str),
        Some("/home/coder/work/tree/.tddy/shim:/usr/local/bin:/usr/bin:/bin")
    );
}
