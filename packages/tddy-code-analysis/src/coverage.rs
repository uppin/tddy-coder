//! llvm-cov coverage capture: instrumented test harnesses ([`crate::harness_source`] builds them), per-test
//! profiles, merge + export (`export`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::capture_notes::write_capture_notes;
use crate::crap::RustFileCoverage;
use crate::error::{AnalysisError, Result};
use crate::harness_source::{run_single_test, tests_of, HarnessSource, LlvmTools, TestHarness};

mod export;

use export::{
    export_profile, normalize_export, split_executed, write_denominator, DenominatorFile,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RustRegion {
    #[serde(rename = "startLine")]
    pub start_line: u32,
    #[serde(rename = "startCol")]
    pub start_col: u32,
    #[serde(rename = "endLine")]
    pub end_line: u32,
    #[serde(rename = "endCol")]
    pub end_col: u32,
    pub count: u32,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PerTestRustFile {
    pub regions: Vec<RustRegion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestMeta {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub spec: String,
    pub line: Option<u32>,
    pub status: String,
    #[serde(rename = "durationMs")]
    pub duration_ms: u32,
    pub lang: String,
}

/// Stable region identity shared with per-test artifacts.
pub fn region_key(region: &RustRegion) -> String {
    format!(
        "{}:{}-{}:{}",
        region.start_line, region.start_col, region.end_line, region.end_col
    )
}

/// md5(spec + NUL + name), first 16 hex chars — matches qape artifact ids.
pub fn test_artifact_id(spec: &str, name: &str) -> String {
    let digest = md5::compute(format!("{spec}\0{name}"));
    format!("{digest:x}").chars().take(16).collect()
}

fn cargo_manifest_dir(crate_path: &Path) -> Result<PathBuf> {
    let manifest = if crate_path.is_dir() {
        crate_path.join("Cargo.toml")
    } else {
        crate_path.to_path_buf()
    };
    if !manifest.is_file() {
        return Err(AnalysisError::NotACrate {
            path: manifest.display().to_string(),
        });
    }
    Ok(manifest
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(".")))
}

/// A step in a capture worth surfacing.
///
/// The library itself never prints. Callers decide whether and how to render
/// these, so a capture stays usable from a TUI, where stray stdout would
/// corrupt the display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureProgress<'a> {
    /// The instrumented build has begun. The longest silent phase, and the one
    /// most easily mistaken for a hang.
    BuildStarted,
    /// Something about the tests the capture does not run, or runs outside their build system's sandbox.
    /// Said once each: after the build, or when the harness that ignores a test is listed.
    Notice { message: &'a str },
    /// The build produced this many runnable libtest harnesses.
    BuildFinished { harnesses: usize },
    /// A harness's tests have been enumerated and are about to run.
    HarnessStarted {
        index: usize,
        total: usize,
        spec: &'a str,
        tests: usize,
    },
    /// One test ran and its per-test artifacts were written.
    TestCaptured {
        index: usize,
        total: usize,
        name: &'a str,
        status: &'a str,
    },
    /// The denominator has been written and the capture is complete.
    Finished { tests: usize, files: usize },
}

/// Capture per-test Rust coverage for the crate at `crate_path`, writing into `coverage_dir`.
///
/// `progress` is called as the capture advances; pass `&mut |_| {}` to stay silent.
///
/// `cancelled` is checked before the instrumented build and before every test, and a capture that
/// finds it true stops with [`AnalysisError::Cancelled`] rather than with the `Ok(())` of a
/// capture that finished. Pass `&crate::never_cancelled` when nobody can hang up. The build itself
/// is one unit and cannot be interrupted part way, which is why the check before it matters: it is
/// the difference between a cancelled capture costing nothing and costing ten minutes.
///
/// `fs` is the filesystem port it goes through.
pub fn capture_coverage_on(
    fs: &dyn tddy_fs_contract::Fs,
    crate_path: &Path,
    coverage_dir: &Path,
    cancelled: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(CaptureProgress<'_>),
) -> Result<()> {
    let manifest_dir = cargo_manifest_dir(crate_path)?;
    // Absolute, because a harness runs from a directory of its own and the Bazel workspace is above it.
    let manifest_dir = fs.canonicalize(&manifest_dir)?;
    if cancelled() {
        return Err(capture_cancelled(0));
    }
    let per_test = coverage_dir.join("per-test");
    fs.create_dir_all(&per_test)?;

    progress(CaptureProgress::BuildStarted);
    let built = HarnessSource::for_crate(fs, &manifest_dir).build(fs, &manifest_dir)?;
    for message in &built.notices {
        progress(CaptureProgress::Notice { message });
    }
    let mut gathered = Gathered {
        denominator: BTreeMap::new(),
        notes: built.notices.clone(),
    };
    let context = CaptureContext {
        manifest_dir: &manifest_dir,
        per_test: &per_test,
        tools: &built.tools,
        source_root: &built.source_root,
        fs,
    };
    let captured = capture_harnesses(
        &context,
        &built.harnesses,
        &mut gathered,
        cancelled,
        progress,
    );
    // Removed however the capture ended: it holds what the tests wrote to their temporary directory.
    if let Some(scratch) = &built.scratch {
        let _ = fs.remove_dir_all(scratch);
    }
    let captured = captured?;

    write_denominator(fs, coverage_dir, &gathered.denominator)?;
    write_capture_notes(fs, coverage_dir, &gathered.notes)?;
    progress(CaptureProgress::Finished {
        tests: captured,
        files: gathered.denominator.len(),
    });
    Ok(())
}

/// What the tests of a capture add up to.
struct Gathered {
    denominator: BTreeMap<String, DenominatorFile>,
    /// What the artifacts alone do not show, for [`crate::capture_notes`].
    notes: Vec<String>,
}

/// Run every test of every harness, one at a time, and say how many ran.
fn capture_harnesses(
    context: &CaptureContext<'_>,
    harnesses: &[TestHarness],
    gathered: &mut Gathered,
    cancelled: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(CaptureProgress<'_>),
) -> Result<usize> {
    progress(CaptureProgress::BuildFinished {
        harnesses: harnesses.len(),
    });
    let mut captured = 0usize;
    for (position, harness) in harnesses.iter().enumerate() {
        if cancelled() {
            return Err(capture_cancelled(captured));
        }
        let listed = tests_of(harness)?;
        let tests = listed.run;
        progress(CaptureProgress::HarnessStarted {
            index: position + 1,
            total: harnesses.len(),
            spec: &harness.spec,
            tests: tests.len(),
        });
        for ignored in &listed.ignored {
            let message = format!(
                "not run: {ignored} of {}, which is #[ignore]d",
                harness.spec
            );
            progress(CaptureProgress::Notice { message: &message });
            gathered.notes.push(message);
        }
        for (test_position, test_name) in tests.iter().enumerate() {
            if cancelled() {
                return Err(capture_cancelled(captured));
            }
            let status = capture_one_test(context, harness, test_name, &mut gathered.denominator)?;
            captured += 1;
            if status != "passed" {
                gathered.notes.push(format!(
                    "failed: {test_name} of {}; what it did not reach counts as uncovered",
                    harness.spec
                ));
            }
            progress(CaptureProgress::TestCaptured {
                index: test_position + 1,
                total: tests.len(),
                name: test_name,
                status: &status,
            });
        }
    }
    Ok(captured)
}

/// The refusal a cancelled capture ends with, naming how far it got.
///
/// The denominator is named because it is the one artefact a stopped capture never has: it is
/// written last, out of every test's export, so no later report can stand on a capture that
/// stopped — and a reader deciding whether to start again wants to know that rather than guess.
fn capture_cancelled(captured: usize) -> AnalysisError {
    AnalysisError::Cancelled {
        work: "coverage capture".to_string(),
        reached: format!("{captured} test(s) captured, and no denominator was written"),
    }
}

/// Paths shared by every per-test capture, kept together so
/// [`capture_one_test`] stays within a readable parameter count.
struct CaptureContext<'a> {
    manifest_dir: &'a Path,
    per_test: &'a Path,
    tools: &'a LlvmTools,
    source_root: &'a Path,
    fs: &'a dyn tddy_fs_contract::Fs,
}

/// Run one test under its own profile, export it, and write its two artifacts.
/// Returns the test's libtest status.
fn capture_one_test(
    context: &CaptureContext<'_>,
    harness: &TestHarness,
    test_name: &str,
    denominator: &mut BTreeMap<String, DenominatorFile>,
) -> Result<String> {
    let id = test_artifact_id(&harness.spec, test_name);
    // Keyed by artifact id, not a running index: ids are unique across
    // harnesses, so concurrent suites cannot clobber each other's profiles.
    let profraw = std::env::temp_dir().join(format!("tddy-coverage-{id}.profraw"));
    let profdata = std::env::temp_dir().join(format!("tddy-coverage-{id}.profdata"));

    // A profile an earlier capture left behind must not be read as this run's.
    let _ = context.fs.remove_file(&profraw);
    let status = run_single_test(harness, test_name, &profraw)?;
    if !context.fs.exists(&profraw) {
        return Err(AnalysisError::Harness(format!(
            "test {test_name} of {} wrote no coverage profile: it was killed or aborted, or its harness is \
             not instrumented",
            harness.spec
        )));
    }
    let exported = export_profile(context, &profdata, &profraw, &harness.executable)?;
    let executed = split_executed(
        &normalize_export(&exported, context.source_root),
        denominator,
    );

    let meta = TestMeta {
        id: id.clone(),
        name: test_name.to_string(),
        full_name: test_name.to_string(),
        spec: harness.spec.clone(),
        line: None,
        status: status.clone(),
        duration_ms: 0,
        lang: "rust".to_string(),
    };

    context.fs.write(
        &context.per_test.join(format!("{id}.meta.json")),
        serde_json::to_string_pretty(&meta)?.as_bytes(),
    )?;
    context.fs.write(
        &context.per_test.join(format!("{id}.rust.json")),
        serde_json::to_string_pretty(&executed)?.as_bytes(),
    )?;

    let _ = context.fs.remove_file(&profraw);
    let _ = context.fs.remove_file(&profdata);
    Ok(status)
}

/// Load `rust-coverage-final.json` or fail if missing.
///
/// `fs` is the filesystem port it goes through.
pub fn load_rust_final_on(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
) -> Result<BTreeMap<String, RustFileCoverage>> {
    let path = coverage_dir.join("rust-coverage-final.json");
    if fs
        .metadata_follow(&path)
        .map(|m| m.kind != tddy_fs_contract::FsKind::File)
        .unwrap_or(true)
    {
        return Err(AnalysisError::MissingCoverage {
            path: path.display().to_string(),
        });
    }
    let contents = fs.read_to_string(&path)?;
    Ok(serde_json::from_str(&contents)?)
}

/// Load per-test meta files from `coverage_dir/per-test/*.meta.json`.
///
/// `fs` is the filesystem port it goes through.
pub fn load_per_test_meta_on(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
) -> Result<Vec<TestMeta>> {
    let per_test = coverage_dir.join("per-test");
    if fs
        .metadata_follow(&per_test)
        .map(|m| m.kind != tddy_fs_contract::FsKind::Dir)
        .unwrap_or(true)
    {
        return Err(AnalysisError::MissingCoverage {
            path: per_test.display().to_string(),
        });
    }
    let mut metas = Vec::new();
    for path in fs.read_dir(&per_test).map_err(AnalysisError::Io)? {
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".meta.json") {
            continue;
        }
        let contents = fs.read_to_string(&path)?;
        metas.push(serde_json::from_str(&contents)?);
    }
    if metas.is_empty() {
        return Err(AnalysisError::MissingCoverage {
            path: per_test.display().to_string(),
        });
    }
    Ok(metas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness_source::Environment;
    use pretty_assertions::assert_eq;
    use tddy_sandbox_fixtures::executable_script::write_executable_script;

    /// A harness, `llvm-profdata` and `llvm-cov` stood in for by shell programs. Its tests: `fast`, `broken`
    /// (fails), `slow` (`#[ignore]`d) and `killed` (dies before it writes a profile).
    struct StandInHarness {
        directory: tempfile::TempDir,
        listing: &'static str,
        filters: Vec<String>,
    }

    fn a_harness_listing(listing: &'static str) -> StandInHarness {
        StandInHarness {
            directory: tempfile::tempdir().expect("a directory"),
            listing,
            filters: Vec::new(),
        }
    }

    /// What a capture of one harness came to.
    struct Outcome {
        captured: Result<usize>,
        notes: Vec<String>,
        /// The arguments of each test run.
        runs: String,
    }

    impl StandInHarness {
        fn run_with(mut self, argument: &str) -> Self {
            self.filters.push(argument.to_string());
            self
        }

        /// The label of this harness, its own so that no two tests share a profile.
        fn spec(&self) -> String {
            format!("{}:harness", self.directory.path().display())
        }

        /// Where the capture has the test `name` write its profile.
        fn profile_of(&self, name: &str) -> PathBuf {
            let id = test_artifact_id(&self.spec(), name);
            std::env::temp_dir().join(format!("tddy-coverage-{id}.profraw"))
        }

        fn captured(&self) -> Outcome {
            let at = |name: &str| self.directory.path().join(name);
            write_executable_script(
                &at("harness"),
                &format!(
                    "#!/bin/sh\n\
                     case \"$*\" in\n\
                     *--ignored*--list*) printf '{0}' | grep '^slow' || true ;;\n\
                     *--list*) printf '{0}' ;;\n\
                     *killed*) kill -9 $$ ;;\n\
                     *) echo \"$*\" >> \"$0.runs\"; echo profile > \"$LLVM_PROFILE_FILE\"\n\
                        case \"$*\" in *broken*) exit 101 ;; esac ;;\n\
                     esac\n",
                    self.listing
                ),
            );
            write_executable_script(&at("llvm-profdata"), "#!/bin/sh\ncp \"$3\" \"$5\"\n");
            write_executable_script(&at("llvm-cov"), "#!/bin/sh\necho '{\"data\":[]}'\n");
            let fs = &tddy_fs_testing::DiskFs;
            let tools = LlvmTools {
                cov: at("llvm-cov"),
                profdata: at("llvm-profdata"),
            };
            let context = CaptureContext {
                manifest_dir: self.directory.path(),
                per_test: self.directory.path(),
                tools: &tools,
                source_root: self.directory.path(),
                fs,
            };
            let harness = TestHarness {
                executable: at("harness"),
                spec: self.spec(),
                filters: self.filters.clone(),
                working_dir: self.directory.path().to_path_buf(),
                environment: Environment::Exactly(BTreeMap::from([(
                    "PATH".to_string(),
                    "/bin:/usr/bin".into(),
                )])),
                list_profile: at("list.profraw"),
            };
            let mut gathered = Gathered {
                denominator: BTreeMap::new(),
                notes: Vec::new(),
            };
            let captured = capture_harnesses(
                &context,
                &[harness],
                &mut gathered,
                &crate::never_cancelled,
                &mut |_| {},
            );
            Outcome {
                captured,
                notes: gathered.notes,
                runs: std::fs::read_to_string(at("harness.runs")).unwrap_or_default(),
            }
        }
    }

    #[test]
    fn an_ignored_test_is_named_and_is_not_captured_as_passed() {
        // Given
        let harness = a_harness_listing("fast: test\\nslow: test\\n");

        // When
        let outcome = harness.captured();

        // Then
        assert_eq!(outcome.captured.expect("captured"), 1);
        assert_eq!(outcome.runs, "--exact fast --nocapture\n");
        assert_eq!(
            outcome.notes,
            vec![format!(
                "not run: slow of {}, which is #[ignore]d",
                harness.spec()
            )]
        );
    }

    #[test]
    fn a_target_whose_arguments_run_ignored_tests_has_them_captured() {
        // Given
        let harness = a_harness_listing("slow: test\\n").run_with("--include-ignored");

        // When
        let outcome = harness.captured();

        // Then
        assert_eq!(outcome.captured.expect("captured"), 1);
        assert_eq!(outcome.runs, "--exact slow --nocapture --include-ignored\n");
        assert_eq!(outcome.notes, Vec::<String>::new());
    }

    #[test]
    fn a_failed_test_is_captured_and_noted() {
        // Given
        let harness = a_harness_listing("broken: test\\n");

        // When
        let outcome = harness.captured();

        // Then
        assert_eq!(outcome.captured.expect("the capture goes on"), 1);
        assert_eq!(
            outcome.notes,
            vec![format!(
                "failed: broken of {}; what it did not reach counts as uncovered",
                harness.spec()
            )]
        );
    }

    #[test]
    fn a_killed_test_stops_the_capture_by_name_whatever_an_earlier_run_left() {
        // Given a profile that an earlier capture of the same test left behind
        let harness = a_harness_listing("killed: test\\n");
        std::fs::write(harness.profile_of("killed"), "stale").expect("a profile");

        // When
        let outcome = harness.captured();

        // Then
        let refused = outcome.captured.expect_err("no profile").to_string();
        assert!(
            refused.contains(&format!(
                "test killed of {} wrote no coverage profile",
                harness.spec()
            )),
            "{refused}"
        );
    }
}
