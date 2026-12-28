//! How this crate runs Bazel: the way the repository's own scripts do (`scripts/bazel-run.sh`).
//!
//! Bazel is the one `TDDY_BAZEL` names, else the first `bazel` or `bazelisk` on [`CLEAN_PATH`], and it
//! is run in an environment of its own — not the caller's `PATH`, which may hold a toolchain the build
//! must not pick up — with the version `.bazelversion` names and no user `bazelrc`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::spawn_record::SpawnRecorder;
use crate::{RestructureError, Result};

pub mod project;

/// The variable naming the Bazel to run.
pub const BAZEL_VARIABLE: &str = "TDDY_BAZEL";

/// The `PATH` Bazel is run with.
pub const CLEAN_PATH: &str = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// What is carried over from the caller's environment.
const KEPT_VARIABLES: [&str; 5] = ["HOME", "USER", "LOGNAME", "TMPDIR", "TERM"];

/// The startup option every invocation carries. Changing startup options restarts Bazel's server, so
/// every command of this crate has to carry the same ones.
pub const STARTUP_OPTION: &str = "--nohome_rc";

/// The host's own Bazel settings, below the home directory: where `scripts/bazel-host-registry.sh`
/// writes the registry of a host that cannot reach the public one. [`STARTUP_OPTION`] leaves out
/// `~/.bazelrc`, so every command has to name this file itself, as `scripts/bazel-run.sh` does.
pub const HOST_SETTINGS: &str = ".config/bazel/tddy.bazelrc";

/// The startup options every invocation carries for a user whose home directory is `home`:
/// [`STARTUP_OPTION`], and [`HOST_SETTINGS`] as a `--bazelrc` when that file exists.
pub fn startup_options(fs: &dyn tddy_fs_contract::Fs, home: Option<&Path>) -> Vec<OsString> {
    let mut options = vec![OsString::from(STARTUP_OPTION)];
    if let Some(home) = home {
        let settings = home.join(HOST_SETTINGS);
        if fs
            .metadata_follow(&settings)
            .is_ok_and(|metadata| metadata.kind == tddy_fs_contract::FsKind::File)
        {
            options.push(OsString::from(format!("--bazelrc={}", settings.display())));
        }
    }
    options
}

/// The Bazel a run invokes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bazel {
    program: Option<PathBuf>,
}

impl Bazel {
    /// The Bazel at `program`, whatever the environment says.
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: Some(program.into()),
        }
    }

    /// The program to run.
    ///
    /// # Errors
    ///
    /// Refuses when none is named and [`CLEAN_PATH`] holds neither `bazel` nor `bazelisk`.
    pub fn program(&self, fs: &dyn tddy_fs_contract::Fs) -> Result<PathBuf> {
        if let Some(program) = &self.program {
            return Ok(program.clone());
        }
        if let Some(named) = std::env::var_os(BAZEL_VARIABLE).filter(|named| !named.is_empty()) {
            return Ok(PathBuf::from(named));
        }
        ["bazel", "bazelisk"]
            .iter()
            .flat_map(|name| {
                CLEAN_PATH
                    .split(':')
                    .map(move |directory| Path::new(directory).join(name))
            })
            .find(|candidate| {
                fs.metadata_follow(candidate)
                    .is_ok_and(|metadata| metadata.kind == tddy_fs_contract::FsKind::File)
            })
            .ok_or_else(|| {
                RestructureError::BuildUnavailable(format!(
                    "this workspace builds with Bazel, and no `bazel` or `bazelisk` is on \
                     {CLEAN_PATH} — name one with {BAZEL_VARIABLE}"
                ))
            })
    }

    /// `bazel <startup options> <arguments>` in the workspace at `root`, in the environment the
    /// repository's scripts give Bazel. The home directory comes from the environment, as the kept
    /// variables do: the host's settings live below it.
    ///
    /// # Errors
    ///
    /// Those of [`Bazel::program`].
    pub fn command(
        &self,
        spawns: &SpawnRecorder,
        fs: &dyn tddy_fs_contract::Fs,
        root: &Path,
        arguments: &[String],
    ) -> Result<Command> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut command = spawns.command(self.program(fs)?);
        command
            .current_dir(root)
            .args(startup_options(fs, home.as_deref()))
            .args(arguments)
            .env_clear()
            .envs(environment(fs, root));
        Ok(command)
    }
}

/// The environment Bazel runs in.
fn environment(fs: &dyn tddy_fs_contract::Fs, root: &Path) -> Vec<(&'static str, OsString)> {
    let mut environment: Vec<(&'static str, OsString)> = KEPT_VARIABLES
        .iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (*name, value)))
        .collect();
    environment.push(("PATH", OsString::from(CLEAN_PATH)));
    if let Ok(version) = fs.read_to_string(&root.join(".bazelversion")) {
        environment.push(("USE_BAZEL_VERSION", OsString::from(version.trim())));
    }
    environment
}
