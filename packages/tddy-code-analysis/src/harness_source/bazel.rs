//! The Bazel variant: the package's `rust_test` targets, built with coverage instrumentation and run from
//! their runfiles with the environment `bazel test` gives them.
//!
//! `bazel coverage` is not used: it merges a target's tests into one lcov file, and a capture needs each
//! test's coverage by itself.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;

use super::{
    harnesses_from_query, instrumented_build_arguments, instrumented_configuration,
    no_test_harness, Environment, Harnesses, LlvmTools, TestHarness,
};
use crate::error::{AnalysisError, Result};

mod not_run;

/// The `PATH` `bazel test` gives a hermetic test.
const HERMETIC_PATH: &str = "/bin:/usr/bin:/usr/local/bin";
/// The directory of the main repository inside a runfiles tree, where a test starts.
const MAIN_RUNFILES: &str = "_main";
/// What `bazel cquery` is asked about each target: one JSON object per line.
const DESCRIPTION: &str = concat!(
    "(lambda p: json.encode({",
    "\"label\": str(target.label), ",
    "\"incompatible\": \"IncompatiblePlatformProvider\" in p, ",
    "\"environment\": p[\"RunEnvironmentInfo\"].environment if \"RunEnvironmentInfo\" in p else {}, ",
    "\"executable\": p[\"DefaultInfo\"].files_to_run.executable.path ",
    "if \"DefaultInfo\" in p and p[\"DefaultInfo\"].files_to_run.executable else \"\"",
    "}))(providers(target))"
);

/// The `bazel` of one workspace, and what of the caller's environment a test may be given.
pub(crate) struct Bazel {
    pub(crate) launcher: PathBuf,
    pub(crate) workspace: PathBuf,
    pub(crate) caller_path: Option<OsString>,
    pub(crate) user: Option<OsString>,
    /// Where a capture makes its directory of test scratch space.
    pub(crate) temporary: PathBuf,
}

impl Bazel {
    /// `TDDY_BAZEL`, the variable the repository's scripts name a launcher with, or `bazel` or `bazelisk`
    /// from `PATH`.
    pub(crate) fn on_this_host(workspace: &Path) -> Result<Self> {
        let launcher = match std::env::var_os("TDDY_BAZEL") {
            Some(named) => PathBuf::from(named),
            None => which::which("bazel")
                .or_else(|_| which::which("bazelisk"))
                .map_err(|_| {
                    AnalysisError::Bazel(
                        "neither `bazel` nor `bazelisk` is on PATH; TDDY_BAZEL names a launcher kept \
                         elsewhere"
                            .to_string(),
                    )
                })?,
        };
        Ok(Self {
            launcher,
            workspace: workspace.to_path_buf(),
            caller_path: std::env::var_os("PATH"),
            user: std::env::var_os("USER"),
            temporary: std::env::temp_dir(),
        })
    }

    /// What `bazel <arguments>` printed.
    fn run(&self, arguments: &[String]) -> Result<String> {
        let asked = || format!("`bazel {}`", arguments.join(" "));
        let output = Command::new(&self.launcher)
            .args(arguments)
            .current_dir(&self.workspace)
            .output()
            .map_err(|error| {
                AnalysisError::Bazel(format!(
                    "{} could not start {}: {error}",
                    asked(),
                    self.launcher.display()
                ))
            })?;
        if !output.status.success() {
            return Err(AnalysisError::Bazel(format!(
                "{} exited with {}:\n{}",
                asked(),
                output.status,
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// The `rust_test` targets of `package`, the `manual` ones among them.
    fn test_targets(&self, package: &str) -> Result<Vec<Target>> {
        let printed = self.run(&[
            "query".to_string(),
            format!("kind(\"rust_test rule\", {package}:all)"),
            "--output=streamed_jsonproto".to_string(),
        ])?;
        targets_from_query(&printed)
    }

    /// The execution root and the output base of the workspace.
    fn roots(&self) -> Result<(PathBuf, PathBuf)> {
        let printed = self.run(&[
            "info".to_string(),
            "execution_root".to_string(),
            "output_base".to_string(),
        ])?;
        let value = |key: &str| {
            printed
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix(": "))
                .map(PathBuf::from)
                .ok_or_else(|| AnalysisError::Bazel(format!("`bazel info` printed no {key}")))
        };
        Ok((value("execution_root")?, value("output_base")?))
    }

    /// Ask the analysis of `targets`, as the instrumented build configures them.
    fn cquery(&self, package: &str, targets: &[&Target], output: &[String]) -> Result<String> {
        let labels: Vec<&str> = targets.iter().map(|target| target.label.as_str()).collect();
        let mut arguments = vec!["cquery".to_string()];
        arguments.extend(instrumented_configuration(package));
        arguments.push(format!("set({})", labels.join(" ")));
        arguments.extend_from_slice(output);
        self.run(&arguments)
    }

    fn describe(&self, package: &str, targets: &[&Target]) -> Result<Vec<Description>> {
        let printed = self.cquery(
            package,
            targets,
            &[
                "--output=starlark".to_string(),
                format!("--starlark:expr={DESCRIPTION}"),
            ],
        )?;
        printed
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let mut description: Description = serde_json::from_str(line)?;
                // The canonical label of a target of the main repository starts `@@//`.
                description.label = description.label.trim_start_matches('@').to_string();
                Ok(description)
            })
            .collect()
    }

    /// The environment `bazel test` runs `target` in: its test variables, then the target's own.
    fn test_environment(
        &self,
        target: &Target,
        description: &Description,
        runfiles: &Path,
        temporary: &Path,
    ) -> BTreeMap<String, OsString> {
        // A target that runs outside the sandbox for a capability of the host is given the host's `PATH`, as
        // `.bazelrc` forwards it for those tests.
        let path = match &self.caller_path {
            Some(path) if target.tagged("nonhermetic") => path.clone(),
            _ => OsString::from(HERMETIC_PATH),
        };
        let mut variables: BTreeMap<String, OsString> = [
            ("BAZEL_TEST", OsString::from("1")),
            ("HOME", temporary.into()),
            ("PATH", path),
            ("RUNFILES_DIR", runfiles.into()),
            ("TEST_SRCDIR", runfiles.into()),
            ("TEST_TARGET", OsString::from(&target.label)),
            ("TEST_TMPDIR", temporary.into()),
            ("TEST_WORKSPACE", OsString::from(MAIN_RUNFILES)),
            ("TZ", OsString::from("UTC")),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
        if let Some(user) = &self.user {
            variables.insert("USER".to_string(), user.clone());
        }
        variables.extend(
            description
                .environment
                .iter()
                .map(|(name, value)| (name.clone(), OsString::from(value))),
        );
        variables
    }
}

/// A `rust_test` target as `bazel query` states it.
struct Target {
    label: String,
    tags: Vec<String>,
    /// What `bazel test` passes the harness: libtest filters.
    arguments: Vec<String>,
    /// The source of an integration test; the unit tests of a library take theirs from it.
    crate_root: Option<String>,
    tests_a_crate: bool,
}

impl Target {
    fn tagged(&self, tag: &str) -> bool {
        self.tags.iter().any(|own| own == tag)
    }
}

fn targets_from_query(printed: &str) -> Result<Vec<Target>> {
    let mut targets = Vec::new();
    for line in printed.lines().filter(|line| !line.trim().is_empty()) {
        let value: serde_json::Value = serde_json::from_str(line)?;
        let Some(label) = value.pointer("/rule/name").and_then(|name| name.as_str()) else {
            continue;
        };
        let attribute = |name: &str| {
            value
                .pointer("/rule/attribute")
                .and_then(|attributes| attributes.as_array())
                .into_iter()
                .flatten()
                .find(|attribute| attribute["name"] == name)
        };
        let strings = |name: &str| -> Vec<String> {
            attribute(name)
                .and_then(|attribute| attribute["stringListValue"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        };
        let string = |name: &str| -> Option<String> {
            attribute(name)
                .and_then(|attribute| attribute["stringValue"].as_str())
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        };
        targets.push(Target {
            label: label.to_string(),
            tags: strings("tags"),
            arguments: strings("args"),
            crate_root: string("crate_root"),
            tests_a_crate: string("crate").is_some(),
        });
    }
    Ok(targets)
}

/// What `bazel cquery` says of one configured target.
#[derive(Deserialize)]
struct Description {
    label: String,
    incompatible: bool,
    environment: BTreeMap<String, String>,
    /// Relative to the execution root; empty for a target that is not built.
    executable: String,
}

/// Build the instrumented harnesses of `package`, whose crate is at `manifest_dir`.
pub(crate) fn build(
    fs: &dyn tddy_fs_contract::Fs,
    bazel: &Bazel,
    manifest_dir: &Path,
    package: &str,
) -> Result<Harnesses> {
    let targets = bazel.test_targets(package)?;
    if targets.is_empty() {
        return Err(no_test_harness(package));
    }
    let (execution_root, output_base) = bazel.roots()?;
    let descriptions = bazel.describe(package, &targets.iter().collect::<Vec<_>>())?;
    let (incompatible, runnable): (Vec<&Target>, Vec<&Target>) =
        targets.iter().partition(|target| {
            descriptions
                .iter()
                .any(|description| description.label == target.label && description.incompatible)
        });
    if runnable.is_empty() {
        let labels: Vec<&str> = incompatible.iter().map(|t| t.label.as_str()).collect();
        return Err(AnalysisError::Bazel(format!(
            "no rust_test target of {package} can be built for this platform: {}",
            labels.join(", ")
        )));
    }

    let mut arguments = instrumented_build_arguments(package);
    // A wildcard leaves `manual` targets out, so they are asked for by name.
    arguments.extend(
        runnable
            .iter()
            .filter(|target| target.tagged("manual"))
            .map(|target| target.label.clone()),
    );
    bazel.run(&arguments)?;
    let printed = bazel.cquery(package, &runnable, &["--output=files".to_string()])?;
    let executables = harnesses_from_query(package, &execution_root, &printed)?;

    let built = Built {
        package,
        targets: &targets,
        incompatible: &incompatible,
        runnable: &runnable,
        descriptions: &descriptions,
        execution_root: &execution_root,
        output_base: &output_base,
    };
    let scratch = scratch_directory(&bazel.temporary);
    let harnessed = bazel.harnesses(fs, manifest_dir, &built, executables, &scratch);
    // A capture that gets its harnesses removes the directory when it ends; one refused here has no capture.
    if harnessed.is_err() {
        let _ = fs.remove_dir_all(&scratch);
    }
    let (harnesses, tools, notices) = harnessed?;

    Ok(Harnesses {
        harnesses,
        tools,
        source_root: bazel.workspace.clone(),
        notices,
        scratch: Some(scratch),
    })
}

/// What the queries and the build of one package answered.
struct Built<'a> {
    package: &'a str,
    targets: &'a [Target],
    incompatible: &'a [&'a Target],
    runnable: &'a [&'a Target],
    descriptions: &'a [Description],
    execution_root: &'a Path,
    output_base: &'a Path,
}

impl Bazel {
    /// The harnesses the build made, each with its directory under `scratch`, the toolchain's llvm tools, and
    /// what the capture has to say about them.
    fn harnesses(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        manifest_dir: &Path,
        built: &Built<'_>,
        executables: Vec<PathBuf>,
        scratch: &Path,
    ) -> Result<(Vec<TestHarness>, LlvmTools, Vec<String>)> {
        let Built {
            package,
            runnable,
            descriptions,
            execution_root,
            ..
        } = *built;
        let mut harnesses = Vec::with_capacity(executables.len());
        let mut tools = None;
        for (index, executable) in executables.into_iter().enumerate() {
            let (target, description) = runnable
                .iter()
                .find_map(|target| {
                    let description = descriptions.iter().find(|description| {
                        description.label == target.label
                            && execution_root.join(&description.executable) == executable
                    })?;
                    Some((*target, description))
                })
                .ok_or_else(|| {
                    AnalysisError::Bazel(format!(
                        "`bazel cquery` printed {}, which is the program of no rust_test target of {package}",
                        executable.display()
                    ))
                })?;
            let mut runfiles = executable.clone().into_os_string();
            runfiles.push(".runfiles");
            let runfiles = PathBuf::from(runfiles);
            let temporary = scratch.join(index.to_string());
            fs.create_dir_all(&temporary)?;
            if tools.is_none() {
                tools = Some(llvm_tools(description, built.output_base, &runfiles)?);
            }
            harnesses.push(TestHarness {
                environment: Environment::Exactly(self.test_environment(
                    target,
                    description,
                    &runfiles,
                    &temporary,
                )),
                executable,
                spec: target.label.clone(),
                filters: target.arguments.clone(),
                working_dir: runfiles.join(MAIN_RUNFILES),
                list_profile: scratch.join("list-%p.profraw"),
            });
        }

        let notices = not_run::notices(
            fs,
            manifest_dir,
            package,
            built.targets,
            built.incompatible,
            runnable,
            &harnesses,
        )?;
        let tools = tools.ok_or_else(|| no_test_harness(package))?;
        Ok((harnesses, tools, notices))
    }
}

/// A directory of this capture's own, directly under `temporary`: its path stays short, because a test may
/// put a socket in its `TEST_TMPDIR`.
fn scratch_directory(temporary: &Path) -> PathBuf {
    static CAPTURES: AtomicUsize = AtomicUsize::new(0);
    temporary.join(format!(
        "tddy-coverage-bazel-{}-{}",
        std::process::id(),
        CAPTURES.fetch_add(1, Ordering::Relaxed)
    ))
}

/// The toolchain's `llvm-cov` and `llvm-profdata`, which rules_rust names in the environment of a test built
/// for coverage.
fn llvm_tools(description: &Description, output_base: &Path, runfiles: &Path) -> Result<LlvmTools> {
    let tool = |variable: &str| {
        let named = description.environment.get(variable).ok_or_else(|| {
            AnalysisError::Bazel(format!(
                "{} has no {variable} in its environment: --config=coverage-harness has to collect coverage, \
                 with a Rust toolchain that ships llvm-tools",
                description.label
            ))
        })?;
        // Under `external/`, a file of a fetched repository; otherwise a path inside the runfiles.
        Ok::<_, AnalysisError>(if named.starts_with("external/") {
            output_base.join(named)
        } else {
            runfiles.join(named)
        })
    };
    Ok(LlvmTools {
        cov: tool("RUST_LLVM_COV")?,
        profdata: tool("RUST_LLVM_PROFDATA")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tddy_sandbox_fixtures::executable_script::write_executable_script;

    const PACKAGE: &str = "//packages/demo";

    /// What the stand-in Bazel says of one `rust_test` target.
    struct ATarget {
        name: &'static str,
        /// The crate root of an integration test; `None` for the library's unit tests.
        crate_root: Option<&'static str>,
        tags: Vec<&'static str>,
        args: Vec<&'static str>,
        incompatible: bool,
    }

    fn a_unit_target() -> ATarget {
        ATarget {
            name: "demo-unit",
            crate_root: None,
            tags: vec![],
            args: vec![],
            incompatible: false,
        }
    }

    fn an_integration_target(name: &'static str, crate_root: &'static str) -> ATarget {
        ATarget {
            name,
            crate_root: Some(crate_root),
            ..a_unit_target()
        }
    }

    impl ATarget {
        fn tagged(mut self, tags: &[&'static str]) -> Self {
            self.tags = tags.to_vec();
            self
        }

        fn run_with(mut self, args: &[&'static str]) -> Self {
            self.args = args.to_vec();
            self
        }

        fn incompatible_with_this_platform(mut self) -> Self {
            self.incompatible = true;
            self
        }

        fn label(&self) -> String {
            format!("{PACKAGE}:{}", self.name)
        }

        fn output(&self) -> String {
            format!("bazel-out/k8/bin/packages/demo/{}", self.name)
        }

        fn queried(&self) -> String {
            let mut attributes = vec![
                serde_json::json!({"name": "tags", "stringListValue": self.tags}),
                serde_json::json!({"name": "args", "stringListValue": self.args}),
            ];
            attributes.push(match self.crate_root {
                Some(root) => serde_json::json!({
                    "name": "crate_root",
                    "stringValue": format!("{PACKAGE}:{root}"),
                }),
                None => serde_json::json!({
                    "name": "crate",
                    "stringValue": format!("{PACKAGE}:demo"),
                }),
            });
            serde_json::json!({"type": "RULE", "rule": {"name": self.label(), "attribute": attributes}})
                .to_string()
        }

        fn described(&self) -> String {
            let environment = serde_json::json!({
                "CARGO_MANIFEST_DIR": "packages/demo",
                "RUST_LLVM_COV": "external/rust_tools/bin/llvm-cov",
                "RUST_LLVM_PROFDATA": "external/rust_tools/bin/llvm-profdata",
            });
            let executable = if self.incompatible {
                String::new()
            } else {
                self.output()
            };
            serde_json::json!({
                "label": format!("@@{}", self.label()),
                "incompatible": self.incompatible,
                "environment": if self.incompatible { serde_json::json!({}) } else { environment },
                "executable": executable,
            })
            .to_string()
        }
    }

    /// A workspace holding the crate `packages/demo`, and a stand-in `bazel` that answers for it from files
    /// and records each call.
    struct StandInWorkspace {
        directory: tempfile::TempDir,
    }

    fn a_workspace_with(targets: &[ATarget]) -> StandInWorkspace {
        let workspace = StandInWorkspace {
            directory: tempfile::tempdir().expect("a workspace directory"),
        };
        let lines = |line: fn(&ATarget) -> String| -> String {
            targets.iter().map(|target| line(target) + "\n").collect()
        };
        let execution_root = workspace.execution_root();
        workspace.write("answers/query", &lines(ATarget::queried));
        workspace.write("answers/described", &lines(ATarget::described));
        workspace.write(
            "answers/files",
            &targets
                .iter()
                .filter(|target| !target.incompatible)
                .map(|target| target.output() + "\n")
                .collect::<String>(),
        );
        workspace.write(
            "answers/info",
            &format!(
                "execution_root: {}\noutput_base: {}\n",
                execution_root.display(),
                workspace.output_base().display()
            ),
        );
        for target in targets {
            std::fs::create_dir_all(
                execution_root.join(format!("{}.runfiles/_main", target.output())),
            )
            .expect("runfiles");
        }
        std::fs::create_dir_all(workspace.manifest_dir()).expect("the crate's directory");
        write_executable_script(
            &workspace.path("answers/bazel"),
            concat!(
                "#!/bin/sh\n",
                "here=$(dirname \"$0\")\n",
                "echo \"$*\" >> \"$here/calls\"\n",
                "if [ -f \"$here/$1-fails\" ]; then cat \"$here/$1-fails\" >&2; exit 1; fi\n",
                "case \"$1 $*\" in\n",
                "  build*) ;;\n",
                "  cquery*--output=files*) cat \"$here/files\" ;;\n",
                "  cquery*) cat \"$here/described\" ;;\n",
                "  *) cat \"$here/$1\" ;;\n",
                "esac\n",
            ),
        );
        workspace
    }

    impl StandInWorkspace {
        fn path(&self, relative: &str) -> PathBuf {
            self.directory.path().join(relative)
        }

        fn execution_root(&self) -> PathBuf {
            self.path("execroot")
        }

        fn output_base(&self) -> PathBuf {
            self.path("output_base")
        }

        fn manifest_dir(&self) -> PathBuf {
            self.path("packages/demo")
        }

        fn write(&self, relative: &str, contents: &str) {
            let path = self.path(relative);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory");
            std::fs::write(path, contents).expect("the file");
        }

        fn with_source(self, relative: &str, contents: &str) -> Self {
            self.write(&format!("packages/demo/{relative}"), contents);
            self
        }

        fn where_bazel_fails_to(self, verb: &str, saying: &str) -> Self {
            self.write(&format!("answers/{verb}-fails"), saying);
            self
        }

        /// The harness of `target` as a program that lists `all` tests, or `kept` when told to skip.
        fn with_a_harness_listing(self, target: &str, all: &str, kept: &str) -> Self {
            write_executable_script(
                &self.execution_root().join(format!("bazel-out/k8/bin/packages/demo/{target}")),
                &format!(
                    "#!/bin/sh\ncase \"$*\" in *--skip*) printf '{kept}' ;; *) printf '{all}' ;; esac\n"
                ),
            );
            self
        }

        fn harnesses(&self) -> Result<Harnesses> {
            let bazel = Bazel {
                launcher: self.path("answers/bazel"),
                workspace: self.directory.path().to_path_buf(),
                caller_path: Some("/host/bin".into()),
                user: Some("someone".into()),
                temporary: self.path("tmp"),
            };
            build(
                &tddy_fs_testing::DiskFs,
                &bazel,
                &self.manifest_dir(),
                PACKAGE,
            )
        }

        fn calls_of(&self, verb: &str) -> Vec<String> {
            std::fs::read_to_string(self.path("answers/calls"))
                .unwrap_or_default()
                .lines()
                .filter(|call| call.split(' ').next() == Some(verb))
                .map(str::to_string)
                .collect()
        }
    }

    fn variables_of(harness: &TestHarness) -> &BTreeMap<String, OsString> {
        match &harness.environment {
            Environment::Exactly(variables) => variables,
            Environment::Inherited => panic!("a Bazel harness does not inherit the environment"),
        }
    }

    fn refusal_of(harnesses: Result<Harnesses>) -> String {
        harnesses.expect_err("the capture is refused").to_string()
    }

    #[test]
    fn a_harness_is_specified_by_its_label_and_runs_from_the_top_of_its_runfiles() {
        // Given
        let workspace = a_workspace_with(&[an_integration_target("test-port", "tests/port.rs")]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        let executable = workspace
            .execution_root()
            .join("bazel-out/k8/bin/packages/demo/test-port");
        assert_eq!(built.harnesses.len(), 1);
        assert_eq!(built.harnesses[0].spec, "//packages/demo:test-port");
        assert_eq!(built.harnesses[0].executable, executable);
        assert_eq!(
            built.harnesses[0].working_dir,
            PathBuf::from(format!("{}.runfiles/_main", executable.display()))
        );
    }

    #[test]
    fn a_harness_gets_the_targets_environment_and_bazels_test_variables() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        let variables = variables_of(&built.harnesses[0]);
        let value = |name: &str| variables.get(name).cloned().expect(name);
        let runfiles = workspace
            .execution_root()
            .join("bazel-out/k8/bin/packages/demo/demo-unit.runfiles");
        assert_eq!(value("CARGO_MANIFEST_DIR"), "packages/demo");
        assert_eq!(value("TEST_SRCDIR"), runfiles.as_os_str());
        assert_eq!(value("RUNFILES_DIR"), runfiles.as_os_str());
        assert_eq!(value("TEST_WORKSPACE"), "_main");
        assert_eq!(value("HOME"), value("TEST_TMPDIR"));
        assert_eq!(value("PATH"), "/bin:/usr/bin:/usr/local/bin");
    }

    #[test]
    fn a_nonhermetic_target_runs_with_the_callers_path() {
        // Given
        let workspace =
            a_workspace_with(&[
                an_integration_target("nonhermetic-test-tmux", "tests/tmux.rs").tagged(&[
                    "external",
                    "no-sandbox",
                    "nonhermetic",
                    "host-tools",
                ]),
            ]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            variables_of(&built.harnesses[0]).get("PATH"),
            Some(&OsString::from("/host/bin"))
        );
    }

    #[test]
    fn a_nonhermetic_target_is_named_with_the_capability_it_needs() {
        // Given
        let workspace =
            a_workspace_with(&[
                an_integration_target("nonhermetic-test-tmux", "tests/tmux.rs").tagged(&[
                    "external",
                    "no-sandbox",
                    "nonhermetic",
                    "host-tools",
                ]),
            ]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            built.notices,
            vec![
                "//packages/demo:nonhermetic-test-tmux runs on this host, outside Bazel's sandbox; it needs: \
                 host-tools"
                    .to_string()
            ]
        );
    }

    #[test]
    fn the_llvm_tools_of_the_rust_toolchain_are_read_from_the_output_base() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            built.tools,
            LlvmTools {
                cov: workspace
                    .output_base()
                    .join("external/rust_tools/bin/llvm-cov"),
                profdata: workspace
                    .output_base()
                    .join("external/rust_tools/bin/llvm-profdata"),
            }
        );
    }

    #[test]
    fn a_relative_source_of_the_export_is_read_against_the_workspace() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(built.source_root, workspace.directory.path());
    }

    #[test]
    fn the_build_names_the_manual_targets_its_wildcard_would_skip() {
        // Given
        let workspace = a_workspace_with(&[
            a_unit_target(),
            an_integration_target("test-slow", "tests/slow.rs").tagged(&["manual"]),
        ]);

        // When
        workspace.harnesses().expect("two harnesses");

        // Then
        assert_eq!(
            workspace.calls_of("build"),
            vec![
                "build --config=coverage-harness --instrumentation_filter=^//packages/demo[/:] \
                 //packages/demo:all //packages/demo:test-slow"
                    .to_string()
            ]
        );
    }

    #[test]
    fn a_target_the_platform_cannot_build_is_named_and_left_out() {
        // Given
        let workspace = a_workspace_with(&[
            a_unit_target(),
            an_integration_target("test-seatbelt", "tests/seatbelt.rs")
                .tagged(&["manual"])
                .incompatible_with_this_platform(),
        ]);

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(built.harnesses.len(), 1);
        assert_eq!(
            built.notices,
            vec![
                "not run: //packages/demo:test-seatbelt, which Bazel says is incompatible with this \
                 platform"
                    .to_string()
            ]
        );
        assert!(!workspace.calls_of("build")[0].contains("test-seatbelt"));
    }

    #[test]
    fn a_package_whose_targets_this_platform_cannot_build_is_an_error_that_names_them() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target().incompatible_with_this_platform()]);

        // When
        let refused = refusal_of(workspace.harnesses());

        // Then
        assert!(refused.contains("//packages/demo:demo-unit"), "{refused}");
        assert_eq!(workspace.calls_of("build"), Vec::<String>::new());
    }

    #[test]
    fn a_test_file_no_target_builds_is_named() {
        // Given
        let workspace = a_workspace_with(&[an_integration_target("test-port", "tests/port.rs")])
            .with_source("tests/port.rs", "")
            .with_source("tests/needs_a_server.rs", "")
            .with_source("tests/support/mod.rs", "");

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            built.notices,
            vec![
                "not run: tests/needs_a_server.rs, which no rust_test target of //packages/demo builds"
                    .to_string()
            ]
        );
    }

    #[test]
    fn the_tests_inside_a_binary_are_named_since_no_target_builds_them() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()])
            .with_source("src/lib.rs", "#[cfg(test)]\nmod tests {}\n")
            .with_source("src/main.rs", "#[cfg(test)]\nmod tests {}\n");

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            built.notices,
            vec![
                "not run: the tests in src/main.rs, which no rust_test target of //packages/demo builds"
                    .to_string()
            ]
        );
    }

    #[test]
    fn the_unit_tests_of_a_library_without_a_unit_target_are_named() {
        // Given
        let workspace = a_workspace_with(&[an_integration_target("test-port", "tests/port.rs")])
            .with_source("tests/port.rs", "")
            .with_source("src/lib.rs", "")
            .with_source("src/port.rs", "#[cfg(test)]\nmod tests {}\n");

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(
            built.notices,
            vec![
                "not run: the tests in src/port.rs, which no rust_test target of //packages/demo builds"
                    .to_string()
            ]
        );
    }

    #[test]
    fn a_test_the_targets_arguments_skip_is_named() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target().run_with(&["--skip", "wire::slow"])])
            .with_a_harness_listing(
                "demo-unit",
                "wire::fast: test\\nwire::slow: test\\n",
                "wire::fast: test\\n",
            );

        // When
        let built = workspace.harnesses().expect("one harness");

        // Then
        assert_eq!(built.harnesses[0].filters, ["--skip", "wire::slow"]);
        assert_eq!(
            built.notices,
            vec![
                "not run: wire::slow, which the arguments of its Bazel target leave out"
                    .to_string()
            ]
        );
    }

    #[test]
    fn a_capture_refused_after_its_build_leaves_no_scratch_directory() {
        // Given a harness that cannot list the tests its target's arguments are about
        let workspace = a_workspace_with(&[a_unit_target().run_with(&["--skip", "slow"])]);

        // When
        workspace.harnesses().expect_err("no harness to list");

        // Then
        let left: Vec<_> = std::fs::read_dir(workspace.path("tmp"))
            .expect("the capture's temporary directory")
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_failed_build_is_an_error_in_bazels_words() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()])
            .where_bazel_fails_to("build", "ERROR: compiling demo failed");

        // When
        let refused = refusal_of(workspace.harnesses());

        // Then
        assert!(refused.starts_with("bazel failed:"), "{refused}");
        assert!(
            refused.contains("ERROR: compiling demo failed"),
            "{refused}"
        );
    }

    #[test]
    fn a_failed_query_is_an_error_in_bazels_words() {
        // Given
        let workspace = a_workspace_with(&[a_unit_target()])
            .where_bazel_fails_to("query", "ERROR: no such package");

        // When
        let refused = refusal_of(workspace.harnesses());

        // Then
        assert!(refused.contains("ERROR: no such package"), "{refused}");
    }

    #[test]
    fn a_package_with_no_test_target_is_refused_before_anything_is_built() {
        // Given
        let workspace = a_workspace_with(&[]);

        // When
        let refused = refusal_of(workspace.harnesses());

        // Then
        assert!(refused.contains("//packages/demo"), "{refused}");
        assert_eq!(workspace.calls_of("build"), Vec::<String>::new());
    }
}
