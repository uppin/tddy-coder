//! Launch settings that depend on the workspace root a server is started at.
//!
//! A [`LaunchSpec`] is written once per language, and one host serves many roots with it. What a
//! server has to be told about one of them — a project description generated for that tree — is
//! made when the server is started there, by running a command in it.

use std::path::Path;
use std::process::{ExitStatus, Stdio};

use tokio::process::Command;

use crate::allowlist::LaunchSpec;
use crate::error::LspError;
use crate::spawn_observer::{ProcessOutcome, ProcessStart, SpawnObserver};
use crate::stderr_tail::quoted;

/// The purpose a settings command is recorded under.
const SETTINGS_COMMAND: &str = "language-server-settings";

/// How much of a failed command's stderr its refusal carries.
const SAID_LINES: usize = 40;

pub use tddy_lsp_api::api::{RootSettings, RootSettingsSource};

/// `spec` as a server at `root` is started with it: its settings for that root made, by the
/// command its [`RootSettings`] names. The command is killed if the caller stops waiting.
///
/// # Errors
///
/// [`LspError::ServerNotStarted`] when the settings cannot be made: the server would answer about
/// some other description of the tree, which is worse than not answering.
pub(crate) async fn settled_at(
    mut spec: LaunchSpec,
    root: &Path,
    observer: Option<&dyn SpawnObserver>,
) -> Result<LaunchSpec, LspError> {
    let Some(RootSettings(source)) = spec.root_settings.clone() else {
        return Ok(spec);
    };
    let program = spec.program.clone();
    let refused = |reason: String| LspError::ServerNotStarted {
        program: program.clone(),
        reason: format!("its settings for this workspace could not be made: {reason}"),
    };
    let Some(command) = source.command(root).map_err(refused)? else {
        return Ok(spec);
    };
    let output = run(command, observer).await.map_err(refused)?;
    spec.initialization_options = source
        .settings(spec.initialization_options, &output)
        .map_err(refused)?;
    for (name, value) in source.environment() {
        spec.env.retain(|(held, _)| *held != name);
        spec.env.push((name, value));
    }
    Ok(spec)
}

/// What `command` writes to stdout, refusing with its stderr when it fails.
async fn run(
    command: std::process::Command,
    observer: Option<&dyn SpawnObserver>,
) -> Result<String, String> {
    let mut start = start_of(&command);
    let shown = format!("`{} {}`", start.program, start.args.join(" "));
    log::info!("making a language server's settings with {shown}");
    let child = Command::from(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    start.pid = child.as_ref().ok().and_then(|child| child.id());
    let token = observer.map(|observer| observer.started(&start));
    let ended = |outcome: ProcessOutcome| {
        if let (Some(observer), Some(token)) = (observer, token) {
            observer.ended(token, &outcome);
        }
    };
    let output = match child {
        Ok(child) => child.wait_with_output().await,
        Err(error) => Err(error),
    };
    let output = output.map_err(|error| {
        ended(ProcessOutcome::SpawnFailed {
            error: error.to_string(),
        });
        format!("{shown} could not be run: {error}")
    })?;
    ended(outcome_of(output.status));
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = stderr.trim().lines().collect();
    let tail: Vec<String> = lines[lines.len().saturating_sub(SAID_LINES)..]
        .iter()
        .map(|line| quoted(line))
        .collect();
    let tail = tail.join("\n");
    Err(format!("{shown} failed ({}):\n{tail}", output.status))
}

/// What an observer is told of `command`, before it has a process id.
fn start_of(command: &std::process::Command) -> ProcessStart {
    let text = |value: &std::ffi::OsStr| value.to_string_lossy().into_owned();
    ProcessStart {
        purpose: SETTINGS_COMMAND,
        program: text(command.get_program()),
        args: command.get_args().map(text).collect(),
        cwd: command.get_current_dir().map(Path::to_path_buf),
        env_names: command
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .map(|(name, _)| text(name))
            .collect(),
        pid: None,
        operation: None,
    }
}

fn outcome_of(status: ExitStatus) -> ProcessOutcome {
    match status.code() {
        Some(code) => ProcessOutcome::Exited { code },
        None => {
            use std::os::unix::process::ExitStatusExt;
            ProcessOutcome::Signalled {
                signal: status.signal().unwrap_or_default(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Settings made by `sh -c <script>` in the root: what it prints becomes `made`.
    struct APrintingScript(&'static str);

    impl RootSettingsSource for APrintingScript {
        fn command(&self, root: &Path) -> Result<Option<std::process::Command>, String> {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", self.0]).current_dir(root);
            Ok(Some(command))
        }

        fn settings(&self, mut options: Value, output: &str) -> Result<Value, String> {
            options["made"] = json!(output.trim());
            Ok(options)
        }

        fn environment(&self) -> Vec<(String, String)> {
            vec![("DESCRIBED".to_string(), "yes".to_string())]
        }

        fn describe(&self) -> String {
            self.0.to_string()
        }
    }

    fn a_launch_with(script: &'static str) -> LaunchSpec {
        LaunchSpec::new("some-server")
            .with_initialization_options(json!({"kept": true}))
            .with_root_settings(RootSettings::new(APrintingScript(script)))
    }

    #[tokio::test]
    async fn a_launch_is_settled_with_what_its_command_prints_in_the_root() {
        // Given a root
        let root = std::env::temp_dir().canonicalize().expect("a root");

        // When the launch is settled there by a command that says where it is
        let settled = settled_at(a_launch_with("pwd -P"), &root, None)
            .await
            .expect("the settings are made");

        // Then the options carry what it said, beside the launch's own
        assert_eq!(
            settled.initialization_options,
            json!({"kept": true, "made": root})
        );
        assert_eq!(settled.env, [("DESCRIBED".to_string(), "yes".to_string())]);
    }

    #[tokio::test]
    async fn a_command_that_fails_refuses_the_start_with_what_it_said() {
        // Given
        let root = std::env::temp_dir();

        // When the launch is settled by a command that fails
        let refused = settled_at(
            a_launch_with("echo 'no description' >&2; exit 3"),
            &root,
            None,
        )
        .await
        .expect_err("no settings");

        // Then the server is not started, and the command's own words say why
        let words = refused.to_string();
        assert!(
            matches!(refused, LspError::ServerNotStarted { .. })
                && words.contains("no description"),
            "{words}"
        );
    }
}
