//! What rust-analyzer is told about a Bazel workspace.
//!
//! Left to itself rust-analyzer describes a workspace with `cargo metadata`, whose features and `cfg`s
//! are not the ones Bazel compiles with, and whose build scripts it runs with cargo. A Bazel workspace
//! is described to it instead by rules_rust's generator, the same description its own editor setup
//! uses, passed inline as `linkedProjects`. A cargo workspace's launch is untouched.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use serde_json::{json, Value};
use tddy_lsp::RootSettingsSource;

use crate::bazel::{Bazel, STARTUP_OPTION};
use crate::spawn_record::SpawnRecorder;
use crate::RustBuild;

/// rules_rust's generator of a rust-analyzer project, which prints it as discovery messages.
const DISCOVER: &str = "@rules_rust//tools/rust_analyzer:discover_bazel_rust_project";

/// What rust-analyzer is told `cargo` is in a Bazel workspace: a program that does not exist.
///
/// Given a project description it still runs `cargo metadata` on the standard library's sources. It
/// looks under `CARGO_HOME` first (the rustup `cargo` there, whatever its `PATH` holds), then at
/// `CARGO`, so both are taken from it. Unable to run one, it reads the library's layout itself.
const NO_CARGO: &str = "cargo-is-not-run-in-a-bazel-workspace";

/// A `CARGO_HOME` nothing can be in: a path under a file.
const NO_CARGO_HOME: &str = "/dev/null/cargo-is-not-run-in-a-bazel-workspace";

/// The description of a Bazel workspace, made by the workspace's own rules_rust.
#[derive(Debug, Clone)]
pub struct BazelProject {
    bazel: Bazel,
    /// The filesystem port the root is read through, to tell which build system it has.
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl BazelProject {
    /// Descriptions of the roots read through `fs`, made with the default [`Bazel`].
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self::with(Bazel::default(), fs)
    }

    /// Descriptions made with `bazel`.
    pub fn with(bazel: Bazel, fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { bazel, fs }
    }
}

impl RootSettingsSource for BazelProject {
    fn command(&self, root: &Path) -> Result<Option<Command>, String> {
        let fs = &*self.fs;
        let build = RustBuild::of_workspace(fs, root, &BTreeSet::new())
            .map_err(|error| error.to_string())?;
        if build == RustBuild::Cargo {
            return Ok(None);
        }
        let program = self.bazel.program(fs).map_err(|error| error.to_string())?;
        let arguments = [
            "run".to_string(),
            DISCOVER.to_string(),
            "--".to_string(),
            // The generator runs Bazel itself: the same one, with the same startup options, so
            // neither restarts the other's server.
            "--bazel".to_string(),
            program.display().to_string(),
            format!("--bazel_startup_option={STARTUP_OPTION}"),
        ];
        self.bazel
            .command(&SpawnRecorder::discard(), fs, root, &arguments)
            .map(Some)
            .map_err(|error| error.to_string())
    }

    fn environment(&self) -> Vec<(String, String)> {
        [("CARGO", NO_CARGO), ("CARGO_HOME", NO_CARGO_HOME)]
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .to_vec()
    }

    fn settings(&self, mut options: Value, output: &str) -> Result<Value, String> {
        let mut project = project_in(output)?;
        // The commands an editor offers to run. rules_rust 0.75 describes one, `flycheck`, that
        // rust-analyzer 1.94 does not know, and it rejects the whole project over it; nothing here
        // runs any of them.
        if let Some(described) = project.as_object_mut() {
            described.remove("runnables");
        }
        options["linkedProjects"] = json!([project]);
        // The check a description names builds a target on every save; the run has its own gate.
        options["checkOnSave"] = json!(false);
        Ok(options)
    }

    fn section(&self) -> &str {
        "rust-analyzer"
    }

    fn describe(&self) -> String {
        format!(
            "the rules_rust project of a Bazel workspace ({:?})",
            self.bazel
        )
    }
}

/// The project among the generator's discovery messages: one JSON object a line, progress first, then
/// `finished` with the project or `error` with why there is none.
fn project_in(output: &str) -> Result<Value, String> {
    let message = output
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|message| message["kind"] == "finished" || message["kind"] == "error");
    match message {
        Some(mut message) if message["kind"] == "finished" => Ok(message["project"].take()),
        Some(message) => Err(format!(
            "rules_rust could not describe the workspace: {}",
            message["error"].as_str().unwrap_or("it gave no reason")
        )),
        None => Err("rules_rust described no project".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_project() -> BazelProject {
        BazelProject::new(Arc::new(tddy_fs_testing::DiskFs))
    }

    #[test]
    fn the_finished_message_s_project_becomes_the_linked_project() {
        // Given what the generator prints
        let output = "{\"kind\":\"progress\",\"message\":\"working\"}\n\
                      {\"kind\":\"finished\",\"buildfile\":\"/w/BUILD.bazel\",\
                      \"project\":{\"crates\":[],\"runnables\":[{\"kind\":\"flycheck\"}]}}\n";

        // When the launch's settings are made from it
        let settings = a_project()
            .settings(json!({"imports": {"merge": {"glob": false}}}), output)
            .expect("a project");

        // Then the project is linked inline without its runnables, beside the settings the launch had
        assert_eq!(
            settings,
            json!({
                "imports": {"merge": {"glob": false}},
                "linkedProjects": [{"crates": []}],
                "checkOnSave": false,
            })
        );
    }

    #[test]
    fn the_server_is_given_no_cargo_to_run() {
        // When the variables a Bazel root's server is started with are asked for
        let environment = a_project().environment();

        // Then both places it looks for cargo hold nothing
        assert_eq!(
            environment,
            [("CARGO", NO_CARGO), ("CARGO_HOME", NO_CARGO_HOME)]
                .map(|(name, value)| (name.to_string(), value.to_string()))
        );
    }

    #[test]
    fn the_generator_s_error_is_the_refusal() {
        // Given a generator that failed
        let output = "{\"kind\":\"error\",\"error\":\"no such package\",\"source\":null}\n";

        // When the launch's settings are made from it
        let refused = a_project()
            .settings(json!({}), output)
            .expect_err("no project");

        // Then its reason is given
        assert_eq!(
            refused,
            "rules_rust could not describe the workspace: no such package"
        );
    }
}
