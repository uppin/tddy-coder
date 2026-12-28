//! Becoming another OS user: resolving the account, deciding whether privileges must be dropped,
//! and the environment and `PATH` a child impersonating them runs with.
//!
//! Flat-dependency class: `library` (planned by `#flat-ports` p10). Everything here is stateless:
//! a pure function of its arguments, or a libc value lookup — the passwd and group reads
//! ([`resolve_target_account`], [`resolve_pty_os_user`], [`EffectiveIdentity::current`],
//! [`home_dir_for_user`]) take no injected port and hold nothing between calls, and the planners
//! and environment builders are arithmetic over their inputs. It names no deep module and no
//! interface, so a deep module may reach for it directly instead of through the kernel.
//!
//! Lifted from `tddy-daemon-kernel`'s `privilege_drop`, `spawn_as_user` (its pure half) and
//! `user_paths` (the per-user settings read) by `#flat-ports` p10. The kernel re-exports every
//! name — `tddy_daemon_kernel::privilege_drop::…` and `…::user_paths::…` keep resolving — so no
//! caller of the kernel changed; the callers whose deep edge into the kernel this PR cuts import
//! this crate directly.

#[cfg(unix)]
pub use privilege_types::{
    plan_privilege_change, plan_privilege_change_from, resolve_pty_os_user, resolve_target_account,
    CannotBecomeUser, EffectiveIdentity, PrivilegeChange, ResolvedPtyUser, TargetAccount,
};

/// Environment overrides applied to a PTY child impersonating a target OS user.
///
/// Sets `HOME` to the target user's home directory (so per-user config/credentials resolve there)
/// and prepends the user's configured `PATH` extra ahead of the daemon's `PATH` (so a user-local
/// install such as `~/.local/bin/claude` is found). Mirrors the env `tddy_spawn::spawner::spawn_as_user`
/// applies to non-interactive spawns.
pub fn pty_user_env_overrides(
    home_dir: &std::path::Path,
    path_extra: Option<&str>,
) -> Vec<(String, String)> {
    vec![
        ("HOME".to_string(), home_dir.to_string_lossy().into_owned()),
        (
            "PATH".to_string(),
            crate::merge_spawn_child_path(path_extra),
        ),
    ]
}

/// Whether spawning as the target user requires dropping privileges: true unless the target
/// uid+gid already match the daemon's current identity (dev / single-user, where no setuid is
/// needed).
pub fn pty_requires_privilege_drop(
    target_uid: u32,
    target_gid: u32,
    current_uid: u32,
    current_gid: u32,
) -> bool {
    !(target_uid == current_uid && target_gid == current_gid)
}

/// Wrap `argv` so it execs behind `setpriv`, dropping to the target user's uid/gid with
/// initialized supplementary groups. `setpriv` preserves the environment, so the HOME/PATH
/// overrides applied to the command are kept.
pub fn wrap_argv_for_privilege_drop(argv: &[String], uid: u32, gid: u32) -> Vec<String> {
    let mut wrapped = vec![
        "setpriv".to_string(),
        "--reuid".to_string(),
        uid.to_string(),
        "--regid".to_string(),
        gid.to_string(),
        "--init-groups".to_string(),
        "--".to_string(),
    ];
    wrapped.extend_from_slice(argv);
    wrapped
}

/// The `PATH` a spawned child runs with: the daemon process `PATH` with an optional prefix
/// (from the target user's `~/.tddy/config.yaml`) ahead of it.
pub fn merge_spawn_child_path(path_extra: Option<&str>) -> String {
    const FALLBACK: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
    let base = std::env::var("PATH").unwrap_or_else(|_| FALLBACK.to_string());
    let Some(extra) = path_extra.map(str::trim).filter(|s| !s.is_empty()) else {
        return base;
    };
    format!("{}:{}", extra.trim_end_matches(':'), base)
}

/// The absolute path of `program` on the same `PATH` a spawned child is given, or `None`.
///
/// [`tddy_spawn::spawn_as_user::run_output_as_user`] resolves a *relative* program against the
/// daemon's own toolchain root and never consults `PATH` — deliberately, so an operator's
/// configured tool path cannot be shadowed by whatever happens to be on the target user's `PATH`
/// (see [`resolve_tool_path`]). A caller that wants a tool *by name* (`git`, `gh`) therefore has
/// to do the lookup itself, and it has to use the `PATH` the child will actually run with, which
/// is [`merge_spawn_child_path`]'s.
///
/// `None` is a finding, not an error: no entry on that `PATH` holds an executable file of that
/// name. What that means — "not installed" for one tool, "this probe cannot run" for another — is
/// the caller's to decide, because only the caller knows whether the tool's absence is itself an
/// answer.
#[cfg(unix)]
pub fn find_program_on_spawn_child_path(
    fs: &dyn tddy_fs_contract::Fs,
    program: &str,
) -> Option<std::path::PathBuf> {
    find_program_on_path_on(fs, program, &merge_spawn_child_path(None))
}

/// [`find_program_on_spawn_child_path`] with the `PATH` to search passed in rather than read from
/// the environment.
///
/// The split is what makes the lookup testable. Reading `std::env` here would leave a test no way
/// to decide what is on `PATH` except to set the process-wide variable — and `PATH` is process
/// state shared with every other test running in parallel, so a test that swapped it would break
/// whichever unrelated test happened to resolve a binary at that moment. `#[serial]` does not save
/// it either: that serializes a test only against other `#[serial]` tests, not against the several
/// hundred running concurrently beside them. The result is an intermittent failure somewhere else
/// entirely, which is the worst kind to own.
///
/// Same reasoning as `tddy_host_service::host_tooling::classify_gh_auth_status`: the part that is
/// worth pinning is a pure function of its inputs, so it takes them as arguments.
/// [`find_program_on_spawn_child_path`] through the filesystem port.
#[cfg(unix)]
fn find_program_on_path_on(
    fs: &dyn tddy_fs_contract::Fs,
    program: &str,
    path_value: &str,
) -> Option<std::path::PathBuf> {
    path_value
        .split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| std::path::Path::new(dir).join(program))
        .find(|candidate| {
            // `metadata_follow`, which is what `execve` does too — a `PATH` entry is usually
            // a symlink into a package's own tree.
            fs.metadata_follow(candidate).is_ok_and(|meta| {
                meta.kind == tddy_fs_contract::FsKind::File
                    && meta.mode.is_some_and(|mode| mode & 0o111 != 0)
            })
        })
}

/// Resolve `tool_path` (from `dev.daemon.yaml`'s `allowed_tools`, e.g. `"target/debug/tddy-coder"`)
/// to an absolute path anchored to the **daemon's own toolchain root** — never to the target
/// session's `repo_path`.
///
/// The daemon and the `tddy-coder` it spawns are built from the same checkout/workspace (the
/// same `cargo build`, the same `target/` directory) — which *project* a session happens to
/// operate on must not change which binary gets executed. A `repo_path` is just an arbitrary
/// target codebase (it could be a TODO app); it is not expected to contain a `tddy-coder` build
/// of its own, and resolving `tool_path` against it was the bug (a session against
/// `main_repo_path`s that don't coincidentally contain a `tddy-coder` build would spawn the
/// wrong binary — or nothing at all).
///
/// An already-absolute `tool_path` is returned unchanged (an operator override).
pub fn resolve_tool_path(
    tool_path: &str,
    daemon_toolchain_root: &std::path::Path,
) -> std::path::PathBuf {
    resolve_relative_to_daemon_toolchain_root(
        std::path::Path::new(tool_path),
        daemon_toolchain_root,
    )
}

/// Shared absolute/relative resolution rule for [`resolve_tool_path`] and
/// `tddy_spawn::spawn_as_user`'s data-dir resolution: an absolute `path` is returned unchanged
/// (an operator override); a relative `path` is joined onto `daemon_toolchain_root` (the daemon's
/// own process cwd — never the target session's `repo_path`).
pub fn resolve_relative_to_daemon_toolchain_root(
    path: &std::path::Path,
    daemon_toolchain_root: &std::path::Path,
) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        daemon_toolchain_root.join(path)
    }
}

/// The variables `gh` honours ahead of its own login.
pub const GITHUB_TOKEN_VARIABLES: [&str; 4] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];

/// The variables the `coder` CLI reads its deployment and session token from. A daemon holding
/// one account's token must never hand it to a probe run as another user.
pub const CODER_TOKEN_VARIABLES: [&str; 2] = ["CODER_URL", "CODER_SESSION_TOKEN"];

/// Home directory for an OS user (from passwd).
#[cfg(unix)]
pub fn home_dir_for_user(os_user: &str) -> Option<std::path::PathBuf> {
    let mut passwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buf = vec![0u8; 16384];
    let mut result = std::ptr::null_mut();
    let ret = unsafe {
        libc::getpwnam_r(
            std::ffi::CString::new(os_user).ok()?.as_ptr(),
            passwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if ret != 0 || result.is_null() {
        return None;
    }
    let passwd = unsafe { &*result };
    let home = unsafe { std::ffi::CStr::from_ptr(passwd.pw_dir) }.to_string_lossy();
    Some(std::path::PathBuf::from(home.as_ref()))
}

/// Home directory for an OS user — `None` off unix.
#[cfg(not(unix))]
pub fn home_dir_for_user(_os_user: &str) -> Option<std::path::PathBuf> {
    None
}

// ---------------------------------------------------------------------------------------------
// Per–OS-user settings read from `{home}/.tddy/config.yaml` — the home of the user a child runs as.
// ---------------------------------------------------------------------------------------------

/// YAML schema for `{home}/.tddy/config.yaml`.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TddyUserHomeConfig {
    /// Colon-separated directories prepended to `PATH` for spawned `tddy-coder` (e.g. Cursor `agent`).
    #[serde(default)]
    pub spawn_path_extra: Option<String>,
}

/// `spawn_path_extra` from the target user's `~/.tddy/config.yaml`, if set and non-empty.
pub fn spawn_path_extra_for_home(
    fs: &dyn tddy_fs_contract::Fs,
    home: &std::path::Path,
) -> Option<String> {
    load_tddy_user_config_on(fs, home).and_then(|c| {
        c.spawn_path_extra
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    })
}

/// Load `~/.tddy/config.yaml` under `home`. Missing file returns `None`; parse errors are logged.
pub fn load_tddy_user_config_on(
    fs: &dyn tddy_fs_contract::Fs,
    home: &std::path::Path,
) -> Option<TddyUserHomeConfig> {
    let path = home.join(".tddy").join("config.yaml");
    let contents = match fs.read_to_string(&path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::warn!("tddy user config: read {}: {}", path.display(), e);
            return None;
        }
    };
    match serde_yaml::from_str::<TddyUserHomeConfig>(&contents) {
        Ok(c) => Some(c),
        Err(e) => {
            log::warn!("tddy user config: parse {}: {}", path.display(), e);
            None
        }
    }
}

mod privilege_types;

/// The `PATH` lookup callers need *because* [`resolve_tool_path`] deliberately has none.
#[cfg(test)]
// The split is deliberate: the guard only reads a plain outer `#[cfg(test)]` as test code,
// while the pipe and permission bits below only exist on unix.
#[allow(clippy::mixed_attributes_style)]
mod find_program_on_path_tests {
    #![cfg(unix)]
    use super::find_program_on_path_on;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    fn find_program_on_path(program: &str, path_value: &str) -> Option<PathBuf> {
        find_program_on_path_on(&tddy_fs_testing::DiskFs, program, path_value)
    }

    fn an_executable_named(name: &str, in_dir: &Path) -> PathBuf {
        let path = in_dir.join(name);
        std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn a_path_of(dirs: &[&Path]) -> String {
        dirs.iter()
            .map(|d| d.display().to_string())
            .collect::<Vec<_>>()
            .join(":")
    }

    /// The whole point: a bare program name becomes an absolute path, which is the only form
    /// `run_output_as_user` resolves without joining it onto the daemon's own cwd.
    #[test]
    fn finds_an_executable_on_the_path_and_returns_it_absolute() {
        // Given — a PATH whose second entry holds the program
        let dir = tempfile::tempdir().unwrap();
        let expected = an_executable_named("tddy-probe-subject", dir.path());
        let path = format!("/nonexistent-first:{}", dir.path().display());

        // When
        let found = find_program_on_path("tddy-probe-subject", &path);

        // Then
        assert_eq!(
            found,
            Some(expected),
            "a name on PATH resolves to the absolute path of the entry that holds it"
        );
    }

    /// A name nothing on `PATH` holds reports absence rather than inventing a path that would
    /// then fail at exec time as an unrelated-looking error.
    #[test]
    fn reports_absence_for_a_program_no_path_entry_holds() {
        // Given — a PATH of one empty directory
        let dir = tempfile::tempdir().unwrap();

        // When / Then
        assert_eq!(
            find_program_on_path("tddy-probe-subject", &a_path_of(&[dir.path()])),
            None,
            "an empty PATH entry holds nothing, and that is the answer"
        );
    }

    /// A non-executable file of the right name is not the program: `execve` would refuse it, so
    /// reporting it found would turn "not installed" into a permission error one layer down.
    #[test]
    fn skips_a_matching_name_that_is_not_executable() {
        // Given — a file of the right name that cannot be executed
        let dir = tempfile::tempdir().unwrap();
        let not_executable = dir.path().join("tddy-probe-subject");
        std::fs::write(&not_executable, "not a program\n").unwrap();
        std::fs::set_permissions(&not_executable, std::fs::Permissions::from_mode(0o644)).unwrap();

        // When / Then
        assert_eq!(
            find_program_on_path("tddy-probe-subject", &a_path_of(&[dir.path()])),
            None,
            "a file that cannot be executed is not a program that is installed"
        );
    }

    /// Earlier `PATH` entries win, the way the shell and `execvp` resolve — otherwise the probe
    /// would run a different binary than everything else on the host does.
    #[test]
    fn prefers_the_earliest_path_entry_that_holds_the_program() {
        // Given — two PATH entries, both holding an executable of the same name
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let expected = an_executable_named("tddy-probe-subject", first.path());
        an_executable_named("tddy-probe-subject", second.path());

        // When / Then
        assert_eq!(
            find_program_on_path(
                "tddy-probe-subject",
                &a_path_of(&[first.path(), second.path()])
            ),
            Some(expected)
        );
    }

    /// An empty `PATH` is not a crash and not a match — [`merge_spawn_child_path`] falls back to a
    /// real list, but the lookup must not assume it was handed one.
    #[test]
    fn reports_absence_for_an_empty_path() {
        assert_eq!(find_program_on_path("tddy-probe-subject", ""), None);
    }
}
