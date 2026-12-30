//! What the readers of a [`crate::HostServiceImpl`] run their programs through until the daemon
//! hands it something that runs them.

use std::path::Path;

#[cfg(unix)]
use tddy_spawn_api::api::user_processes::{CaptureAsUser, SpawnedAsUser, UserRunRefused};
use tddy_spawn_api::api::user_processes::{UserProcesses, UserRunOutput};

const NOT_GIVEN: &str = "this host was given no way to run programs as another user";

/// What a service that was never given a runner answers with: every run fails, saying so.
#[derive(Debug)]
pub(crate) struct NoUserProcesses;

impl UserProcesses for NoUserProcesses {
    fn is_supervised(&self) -> bool {
        false
    }

    fn run_blocking(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<UserRunOutput, String> {
        Err(NOT_GIVEN.to_string())
    }

    #[cfg(unix)]
    fn start_output_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<SpawnedAsUser, String> {
        Err(NOT_GIVEN.to_string())
    }

    #[cfg(unix)]
    fn run_output_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<CaptureAsUser, UserRunRefused> {
        Err(UserRunRefused::NotPrepared(NOT_GIVEN.to_string()))
    }

    #[cfg(unix)]
    fn run_capture_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<String, String> {
        Err(NOT_GIVEN.to_string())
    }
}
