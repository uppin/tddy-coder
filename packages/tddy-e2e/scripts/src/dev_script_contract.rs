//! Static contract checks shared by the repo-root dev launchers, `web-dev` and `desktop-dev`.
//!
//! Both scripts start a long-lived stack (a daemon, or the Tauri app that hosts one) plus the
//! `tddy-web` Vite dev server, and both grew the same two opt-in preparation steps:
//!
//! * `--build` — build, with Bazel, every binary the running stack can *invoke* (the `dev` set of
//!   `bazel/binaries.tsv`: the session worker, the tool binary, the sandbox runner, the index
//!   daemon, the git shim, the worktree mirror, …), not just the one process the script launches
//!   itself. A missing sibling is not a build error: the resolvers fall back to a bare name on
//!   `PATH`, so the failure surfaces much later as a session that cannot start.
//! * `--resolve-private-repo` — install the JS dependencies through the local private npm
//!   registry instead of the public one.
//!
//! The checks are static (file reads plus `bash -n`); nothing here starts a server or a build.

use std::fs;
use std::path::Path;
use std::process::Command;

/// The script the launchers and `./release` build and stage binaries with.
pub const STAGING_SCRIPT: &str = "scripts/bazel-bins.sh";

/// The set of [`BINARIES_TABLE`] a running development stack starts.
pub const DEV_SET: &str = "dev";

/// The package-manager script both launchers delegate `--resolve-private-repo` to.
pub const LOCAL_REGISTRY_SCRIPT: &str = "local-registry-install";

/// The table of the binaries Bazel builds: name, label and the sets each belongs to.
pub const BINARIES_TABLE: &str = "bazel/binaries.tsv";

/// Whether `table` (the text of [`BINARIES_TABLE`]) puts `binary` in `set`.
pub fn in_binary_set(table: &str, binary: &str, set: &str) -> bool {
    table.lines().any(|row| {
        let mut fields = row.split('\t');
        fields.next() == Some(binary)
            && fields
                .nth(1)
                .is_some_and(|sets| sets.split(',').any(|member| member == set))
    })
}

/// Whether `./release` builds `binary`: it stages the `release` set of [`BINARIES_TABLE`] through
/// [`STAGING_SCRIPT`].
pub fn release_builds(repo_root: &Path, binary: &str) -> bool {
    // The script builds its argument list first and makes its one call to the staging script after,
    // so the two are not on one line.
    let release_code = shell_code_lines(&read_repo_file(repo_root, "release"));
    let stages_the_release_set = release_code
        .iter()
        .any(|line| line.contains(STAGING_SCRIPT))
        && release_code
            .iter()
            .any(|line| line.contains("--set release"));
    let in_the_release_set = in_binary_set(
        &read_repo_file(repo_root, BINARIES_TABLE),
        binary,
        "release",
    );
    log::debug!(
        "release_builds binary={binary} stages_the_release_set={stages_the_release_set} \
         in_the_release_set={in_the_release_set}"
    );
    stages_the_release_set && in_the_release_set
}

/// `bash -n` must accept the script.
pub fn verify_syntax(path: &Path) {
    let path_str = path.to_str().expect("dev script path must be UTF-8");
    let status = Command::new("bash")
        .args(["-n", path_str])
        .status()
        .unwrap_or_else(|e| panic!("spawn bash -n for {path_str}: {e}"));
    assert!(
        status.success(),
        "bash -n {path_str} must exit 0 (syntax); got {:?}",
        status.code()
    );
}

/// Returns true if the script's usage block documents `flag`.
///
/// Usage lines are the only place a developer looks for a flag, and both scripts pass unrecognised
/// arguments straight through to the process they launch — so an undocumented flag is invisible
/// *and* silently reinterpreted by the daemon or by the desktop launcher.
pub fn documents_flag_in_usage(contents: &str, flag: &str) -> bool {
    let documented = contents
        .lines()
        .take_while(|l| l.starts_with('#') || l.trim().is_empty())
        .any(|l| l.contains(flag));
    log::debug!("documents_flag_in_usage flag={flag} documented={documented}");
    documented
}

/// Returns true if the script matches `flag` as its own argument rather than forwarding it.
pub fn consumes_flag(contents: &str, flag: &str) -> bool {
    let consumed = contents.contains(&format!("{flag})"))
        || contents.contains(&format!("\"{flag}\""))
        || contents.contains(&format!("= \"{flag}\""));
    log::debug!("consumes_flag flag={flag} consumed={consumed}");
    consumed
}

/// PRD: `--build` and `--resolve-private-repo` are documented, parsed, and consumed by the script
/// itself — never appended to the arguments handed to `tddy-daemon` or to the application binary.
pub fn verify_declares_and_consumes_new_flags(contents: &str, label: &str) {
    log::info!("verify_declares_and_consumes_new_flags: start label={label}");
    for flag in ["--build", "--resolve-private-repo"] {
        assert!(
            documents_flag_in_usage(contents, flag),
            "{label} must document {flag} in its usage header"
        );
        assert!(
            consumes_flag(contents, flag),
            "{label} must match {flag} as its own argument, not forward it to the process it \
             launches"
        );
    }
    log::info!("verify_declares_and_consumes_new_flags: ok");
}

/// PRD: `--build` builds the `dev` set of the one table, through the one staging script, so the two
/// launchers and the table cannot drift apart.
pub fn verify_build_flag_stages_the_dev_set(contents: &str, label: &str) {
    log::info!("verify_build_flag_stages_the_dev_set: start label={label}");
    let code = shell_code_lines(contents);
    assert!(
        code.iter().any(|line| line.contains(STAGING_SCRIPT)),
        "{label} must build through {STAGING_SCRIPT}"
    );
    let asks_for_the_set = format!("--set {DEV_SET}");
    assert!(
        code.iter().any(|line| line.contains(&asks_for_the_set)),
        "{label} --build must stage the `{DEV_SET}` set of {BINARIES_TABLE}, not a list of its own"
    );
    log::info!("verify_build_flag_stages_the_dev_set: ok");
}

/// PRD: `--resolve-private-repo` delegates to the repo's existing local-registry install
/// (`bun run local-registry-install` — lock resolution plus a registry-pinned install), never a
/// bare `bun install`, which would resolve against the public registry the flag exists to avoid.
pub fn verify_private_repo_flag_delegates_to_local_registry(contents: &str, label: &str) {
    log::info!("verify_private_repo_flag_delegates_to_local_registry: start label={label}");
    assert!(
        contents.contains(LOCAL_REGISTRY_SCRIPT),
        "{label} --resolve-private-repo must delegate to `bun run {LOCAL_REGISTRY_SCRIPT}`"
    );
    for line in contents.lines() {
        let code = line.split('#').next().unwrap_or("");
        assert!(
            !code.contains("bun install"),
            "{label} must not run a bare `bun install` (public registry); use \
             {LOCAL_REGISTRY_SCRIPT}: {line}"
        );
    }
    log::info!("verify_private_repo_flag_delegates_to_local_registry: ok");
}

/// PRD: every binary `install` ships as an invocable sibling is in the `dev` set.
///
/// `install`'s `DESKTOP_BINARIES` is the production statement of "these binaries must sit beside
/// the daemon", and the resolvers in the running stack look for exactly those next to
/// `current_exe()`. A dev run resolves the same way against `target/debug`, so the two lists are
/// the same contract and this is what keeps them from drifting.
pub fn verify_dev_set_covers_installed_siblings(table: &str, install_contents: &str) {
    log::info!("verify_dev_set_covers_installed_siblings: start");
    let desktop_binaries = install_contents
        .lines()
        .find(|l| l.trim_start().starts_with("DESKTOP_BINARIES="))
        .expect("install must declare a DESKTOP_BINARIES list");
    let declared: Vec<&str> = desktop_binaries
        .trim_end_matches(')')
        .split('(')
        .nth(1)
        .expect("DESKTOP_BINARIES must be a shell array")
        .split_whitespace()
        .collect();
    assert!(
        !declared.is_empty(),
        "install's DESKTOP_BINARIES must name at least one binary"
    );
    for name in declared {
        assert!(
            in_binary_set(table, name, DEV_SET),
            "{BINARIES_TABLE} must put {name} in the `{DEV_SET}` set: install ships it as a sibling \
             of the daemon, so a dev run has to build it into target/debug too"
        );
    }
    log::info!("verify_dev_set_covers_installed_siblings: ok");
}

/// Reads a repo-root file, panicking with the path on failure.
pub fn read_repo_file(repo_root: &Path, relative: &str) -> String {
    let path = repo_root.join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The script's code, one trimmed line each, with every comment removed and blank lines dropped.
///
/// Static contract tests look for command lines; matched against the raw file, a needle is also
/// satisfied by a comment that merely mentions the command, so a removed call would go unnoticed.
/// A `#` opens a comment only at the start of a word and outside quotes, which keeps `${#a[@]}`,
/// `$#` and `\#` as code.
pub fn shell_code_lines(contents: &str) -> Vec<String> {
    contents
        .lines()
        .map(strip_shell_comment)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn strip_shell_comment(line: &str) -> &str {
    let (mut single, mut double, mut escaped) = (false, false, false);
    let mut previous: Option<char> = None;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' && !single {
            escaped = true;
        } else if c == '\'' && !double {
            single = !single;
        } else if c == '"' && !single {
            double = !double;
        } else if c == '#' && !single && !double && previous.is_none_or(char::is_whitespace) {
            return &line[..i];
        }
        previous = Some(c);
    }
    line
}

#[cfg(test)]
mod shell_code_lines_tests {
    use super::shell_code_lines;

    #[test]
    fn comments_are_removed_and_hashes_in_code_are_kept() {
        // Given
        let script = "# dev_livekit_up in a header\n  foo  # trailing dev_livekit_up\n[ \"${#a[@]}\" -gt 0 ] && echo \"# not a comment\" '#' \\#x\n\n";

        // When
        let code = shell_code_lines(script);

        // Then
        assert_eq!(
            code,
            vec![
                "foo".to_owned(),
                "[ \"${#a[@]}\" -gt 0 ] && echo \"# not a comment\" '#' \\#x".to_owned(),
            ]
        );
    }
}
