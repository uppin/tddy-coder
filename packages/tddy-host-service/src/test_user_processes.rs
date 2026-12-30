//! [`UserProcesses`] for this crate's unit tests: it starts the program as the test's own user,
//! the one account a test can start a child as without privilege.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use tddy_spawn_api::api::user_processes::{
    CaptureAsUser, SpawnedAsUser, UserProcesses, UserRunOutput, UserRunRefused,
};

/// The processes of an unsupervised host, for a test that asks only about its own user.
pub(crate) fn processes_of_the_test_user() -> Arc<dyn UserProcesses> {
    Arc::new(TestUsersProcesses)
}

#[derive(Debug)]
struct TestUsersProcesses;

impl TestUsersProcesses {
    fn command(os_user: &str, program: &Path, args: &[String]) -> Result<Command, String> {
        let own = std::env::var("USER").map_err(|e| format!("USER is not set: {e}"))?;
        if os_user != own {
            return Err(format!(
                "a test can run a program as {own} only, not {os_user}"
            ));
        }
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(command)
    }

    fn output(os_user: &str, program: &Path, args: &[String]) -> Result<Output, String> {
        Self::command(os_user, program, args)?
            .output()
            .map_err(|e| format!("{}: {e}", program.display()))
    }
}

impl UserProcesses for TestUsersProcesses {
    fn is_supervised(&self) -> bool {
        false
    }

    fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        let output = Self::output(os_user, program, args)?;
        Ok(UserRunOutput {
            status: output.status.code().unwrap_or(-1),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    fn start_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<SpawnedAsUser, String> {
        let mut child = Self::command(os_user, program, args)?
            .spawn()
            .map_err(|e| format!("{}: {e}", program.display()))?;
        match (child.stdout.take(), child.stderr.take()) {
            (Some(stdout), Some(stderr)) => Ok(SpawnedAsUser {
                resolved_program: program.to_path_buf(),
                child,
                stdout,
                stderr,
            }),
            _ => Err(format!("{} started without its pipes", program.display())),
        }
    }

    fn run_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<CaptureAsUser, UserRunRefused> {
        let mut command =
            Self::command(os_user, program, args).map_err(UserRunRefused::NotPrepared)?;
        Ok(CaptureAsUser {
            resolved_program: program.to_path_buf(),
            result: command.output(),
        })
    }

    fn run_capture_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<String, String> {
        let output = Self::output(os_user, program, args)?;
        if !output.status.success() {
            return Err(format!(
                "{} exited with {}: {}",
                program.display(),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}
