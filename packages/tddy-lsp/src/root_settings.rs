//! Launch settings that depend on the workspace root a server is started at.
//!
//! A [`LaunchSpec`] is written once per language, and one host serves many roots with it. What a
//! server has to be told about one of them — a project description generated for that tree — is
//! made when the server is started there, by running a command in it.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::process::Command;

use crate::allowlist::LaunchSpec;
use crate::error::LspError;
use crate::spawn_observer::{ProcessOutcome, ProcessStart, SpawnObserver};

/// The purpose a settings command is recorded under.
const SETTINGS_COMMAND: &str = "language-server-settings";

/// How much of a failed command's stderr its refusal carries.
const SAID_LINES: usize = 40;

/// Where a launch's `initializationOptions` for one root come from.
pub trait RootSettingsSource: Send + Sync {
    /// The command to run for a server at `root`, `None` where the launch's own settings are right.
    fn command(&self, root: &Path) -> Result<Option<std::process::Command>, String>;

    /// Variables the server is started with at a root this source describes, over the launch's own.
    fn environment(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// `options`, the launch's own, made into the root's from what the command wrote to stdout.
    fn settings(&self, options: Value, output: &str) -> Result<Value, String>;

    /// The `workspace/configuration` section the server reads these settings under, which is how a
    /// server already running is given them again.
    fn section(&self) -> &str;

    /// The source in words: two launches whose sources say the same are equal.
    fn describe(&self) -> String;
}

/// A launch's [`RootSettingsSource`].
#[derive(Clone)]
pub struct RootSettings(Arc<dyn RootSettingsSource>);

impl RootSettings {
    /// Settings made by `source`.
    pub fn new(source: impl RootSettingsSource + 'static) -> Self {
        Self(Arc::new(source))
    }
}

impl fmt::Debug for RootSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RootSettings({})", self.0.describe())
    }
}

impl PartialEq for RootSettings {
    fn eq(&self, other: &Self) -> bool {
        self.0.describe() == other.0.describe()
    }
}

impl Eq for RootSettings {}

impl LaunchSpec {
    /// This launch as a server at `root` is started with it: its settings for that root made, by the
    /// command its [`RootSettings`] names. The command is killed if the caller stops waiting.
    ///
    /// # Errors
    ///
    /// [`LspError::ServerNotStarted`] when the settings cannot be made: the server would answer about
    /// some other description of the tree, which is worse than not answering.
    pub(crate) async fn settled_at(
        mut self,
        root: &Path,
        observer: Option<&dyn SpawnObserver>,
    ) -> Result<Self, LspError> {
        let Some(RootSettings(source)) = self.root_settings.clone() else {
            return Ok(self);
        };
        let program = self.program.clone();
        let refused = |reason: String| LspError::ServerNotStarted {
            program: program.clone(),
            reason: format!("its settings for this workspace could not be made: {reason}"),
        };
        let Some(command) = source.command(root).map_err(refused)? else {
            return Ok(self);
        };
        let output = run(command, observer).await.map_err(refused)?;
        self.initialization_options = source
            .settings(self.initialization_options, &output)
            .map_err(refused)?;
        for (name, value) in source.environment() {
            self.env.retain(|(held, _)| *held != name);
            self.env.push((name, value));
        }
        Ok(self)
    }
}

/// A running server's root settings, kept so that they can be made again.
pub(crate) struct RootDescription {
    source: RootSettings,
    root: PathBuf,
    /// The `initializationOptions` the server holds: the ones it was started with, or the last given.
    held: Mutex<Value>,
    /// The launch's own `workspace/configuration` settings, which the root's are added to.
    configured: Value,
    observer: Option<Arc<dyn SpawnObserver>>,
}

/// Settings made again that are not the ones the server holds.
pub(crate) struct Redescribed {
    /// What the server's `workspace/configuration` requests are now answered from.
    pub(crate) configuration: Value,
    options: Value,
}

impl RootDescription {
    /// The description `spec`, settled at `root`, was made from; `None` for a launch whose settings
    /// no root changes.
    pub(crate) fn of(
        spec: &LaunchSpec,
        root: &Path,
        observer: Option<Arc<dyn SpawnObserver>>,
    ) -> Option<Self> {
        Some(Self {
            source: spec.root_settings.clone()?,
            root: root.to_path_buf(),
            held: Mutex::new(spec.initialization_options.clone()),
            configured: spec.workspace_configuration.clone(),
            observer,
        })
    }

    /// Make the root's settings again. `None` when its source describes nothing there, or describes
    /// what the server already holds.
    pub(crate) async fn again(&self) -> Result<Option<Redescribed>, String> {
        let RootSettings(source) = &self.source;
        let Some(command) = source.command(&self.root)? else {
            return Ok(None);
        };
        let output = run(command, self.observer.as_deref()).await?;
        let held = self.held.lock().unwrap().clone();
        let options = source.settings(held.clone(), &output)?;
        if options == held {
            return Ok(None);
        }
        let mut configuration = match &self.configured {
            Value::Object(settings) => Value::Object(settings.clone()),
            _ => Value::Object(Default::default()),
        };
        configuration[source.section()] = options.clone();
        Ok(Some(Redescribed {
            configuration,
            options,
        }))
    }

    /// The server now holds what `told` carries.
    pub(crate) fn now_holds(&self, told: Redescribed) {
        *self.held.lock().unwrap() = told.options;
    }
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
    let tail = lines[lines.len().saturating_sub(SAID_LINES)..].join("\n");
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
    use serde_json::json;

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

        fn section(&self) -> &str {
            "some-server"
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
        let settled = a_launch_with("pwd -P")
            .settled_at(&root, None)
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
    async fn settings_made_again_are_told_only_when_they_differ_from_what_the_server_holds() {
        // Given a server holding what was made of a file in its root
        let root =
            std::env::temp_dir().join(format!("tddy-lsp-redescribed-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a root");
        std::fs::write(root.join("built"), "one").expect("the file");
        let settled = a_launch_with("cat built")
            .settled_at(&root, None)
            .await
            .expect("the settings are made");
        let held = RootDescription::of(&settled, &root, None).expect("made for a root");

        // When they are made again, before and after the file changes
        let unchanged = held.again().await.expect("made again");
        std::fs::write(root.join("built"), "two").expect("the file");
        let changed = held
            .again()
            .await
            .expect("made again")
            .expect("they differ");
        std::fs::remove_dir_all(&root).expect("the root is removed");

        // Then only the change is something to tell, under the source's section
        assert!(unchanged.is_none());
        assert_eq!(
            changed.configuration,
            json!({"some-server": {"kept": true, "made": "two"}})
        );
    }

    #[tokio::test]
    async fn a_command_that_fails_refuses_the_start_with_what_it_said() {
        // Given
        let root = std::env::temp_dir();

        // When the launch is settled by a command that fails
        let refused = a_launch_with("echo 'no description' >&2; exit 3")
            .settled_at(&root, None)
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
