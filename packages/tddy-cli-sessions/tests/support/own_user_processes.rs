//! What a tmux suite runs tmux through. A daemon installs the runner when it builds its session
//! host; these suites have no host, so each installs this one.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use tddy_daemon_kernel_privilege::{
    merge_spawn_child_path, resolve_target_account, EffectiveIdentity,
};
use tddy_spawn_api::api::user_processes::{
    CaptureAsUser, SpawnedAsUser, UserProcesses, UserRunOutput, UserRunRefused,
};

/// Install the runner of an unsupervised host. The first install of a test binary wins, and every
/// install here is the same.
pub fn install() {
    tddy_cli_sessions::tmux::set_user_runner(Arc::new(OwnUserProcesses));
}

/// Runs a program as the test's own user, with the `HOME`, `PATH` and working directory an as-user
/// run has, and refuses any other user.
#[derive(Debug)]
struct OwnUserProcesses;

const NOT_ASKED: &str = "a tmux suite runs a program to its end, and only so";

impl UserProcesses for OwnUserProcesses {
    fn is_supervised(&self) -> bool {
        false
    }

    fn run_blocking(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<UserRunOutput, String> {
        Err(NOT_ASKED.to_string())
    }

    fn start_output_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<SpawnedAsUser, String> {
        Err(NOT_ASKED.to_string())
    }

    fn run_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<CaptureAsUser, UserRunRefused> {
        let own = EffectiveIdentity::current().name;
        if os_user != own {
            return Err(UserRunRefused::CannotBecomeUser(format!(
                "a test can run a program as {own} only, not {os_user}"
            )));
        }
        let home = resolve_target_account(os_user)
            .map_err(UserRunRefused::NotPrepared)?
            .home;
        let result = Command::new(program)
            .args(args)
            .current_dir(&home)
            .env("HOME", &home)
            .env("PATH", merge_spawn_child_path(None))
            .stdin(Stdio::null())
            .output();
        Ok(CaptureAsUser {
            resolved_program: program.to_path_buf(),
            result,
        })
    }

    fn run_capture_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<String, String> {
        Err(NOT_ASKED.to_string())
    }
}
