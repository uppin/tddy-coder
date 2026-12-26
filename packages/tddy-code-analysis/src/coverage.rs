//! llvm-cov coverage capture: instrumented test harnesses ([`crate::harness_source`] builds them), per-test
//! profiles, merge + export.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::crap::{RustFileCoverage, RustFunctionRecord};
use crate::error::{AnalysisError, Result};
use crate::harness_source::{list_tests, run_single_test, HarnessSource, LlvmTools, TestHarness};

const REGION_KINDS: [&str; 5] = ["code", "expansion", "skipped", "gap", "branch"];
/// Path fragments identifying sources that are not part of the crate under
/// analysis: vendored dependencies, the toolchain's own `library/`, and build
/// output. Held as plain substrings so one list can serve both as an llvm-cov
/// `-ignore-filename-regex` and as a Rust-side predicate; none contains a regex
/// metacharacter, so joining them with `|` is a faithful translation.
///
/// Note the cargo entries carry no leading `/`. A registry checkout lives under
/// `$CARGO_HOME`, which defaults to `~/.cargo` — so a pattern anchored at
/// `/cargo/registry/` never matches `/Users/dev/.cargo/registry/`, and every
/// dependency's functions land in the CRAP denominator unmeasured.
const FOREIGN_SOURCE_MARKERS: [&str; 4] = ["cargo/registry/", "cargo/git/", "/rustc/", "/target/"];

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
    /// Said once, after the build.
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

    let mut denominator: BTreeMap<String, DenominatorFile> = BTreeMap::new();

    progress(CaptureProgress::BuildStarted);
    let built = HarnessSource::for_crate(fs, &manifest_dir).build(fs, &manifest_dir)?;
    for message in &built.notices {
        progress(CaptureProgress::Notice { message });
    }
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
        &mut denominator,
        cancelled,
        progress,
    );
    // Removed however the capture ended: it holds what the tests wrote to their temporary directory.
    if let Some(scratch) = &built.scratch {
        let _ = fs.remove_dir_all(scratch);
    }
    let captured = captured?;

    write_denominator(fs, coverage_dir, &denominator)?;
    progress(CaptureProgress::Finished {
        tests: captured,
        files: denominator.len(),
    });
    Ok(())
}

/// Run every test of every harness, one at a time, and say how many ran.
fn capture_harnesses(
    context: &CaptureContext<'_>,
    harnesses: &[TestHarness],
    denominator: &mut BTreeMap<String, DenominatorFile>,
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
        let tests = list_tests(harness, &harness.filters)?;
        progress(CaptureProgress::HarnessStarted {
            index: position + 1,
            total: harnesses.len(),
            spec: &harness.spec,
            tests: tests.len(),
        });
        for (test_position, test_name) in tests.iter().enumerate() {
            if cancelled() {
                return Err(capture_cancelled(captured));
            }
            let status = capture_one_test(context, harness, test_name, denominator)?;
            captured += 1;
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

    let status = run_single_test(harness, test_name, &profraw)?;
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

#[derive(Default)]
struct DenominatorFile {
    regions: BTreeMap<String, RustRegion>,
    functions: BTreeMap<String, RustFunctionRecord>,
}

/// The `-ignore-filename-regex` value handed to `llvm-cov export`, so foreign
/// sources are dropped before they reach us rather than after.
fn foreign_sources_regex() -> String {
    format!("({})", FOREIGN_SOURCE_MARKERS.join("|"))
}

/// Authoritative filter for [`FOREIGN_SOURCE_MARKERS`]. `llvm-cov`'s regex is a
/// pre-filter for payload size; this is what decides what gets analyzed.
fn is_foreign_source(path: &str) -> bool {
    FOREIGN_SOURCE_MARKERS
        .iter()
        .any(|marker| path.contains(marker))
}

/// `llvm-cov export` reads counters out of the instrumented binary itself, so
/// the object file is a required positional argument — omitting it fails with
/// `No filenames specified!`.
fn export_args(binary: &Path, profdata: &Path) -> Vec<String> {
    export_args_with(binary, profdata, export_threads())
}

/// llvm-cov renders the JSON single-threaded unless told otherwise; on a large
/// harness that is the difference between 25s and 5s per test.
fn export_threads() -> usize {
    std::thread::available_parallelism()
        .map(|threads| threads.get())
        .unwrap_or(1)
}

fn export_args_with(binary: &Path, profdata: &Path, threads: usize) -> Vec<String> {
    vec![
        "export".to_string(),
        binary.display().to_string(),
        "-instr-profile".to_string(),
        profdata.display().to_string(),
        "-format=text".to_string(),
        format!("-num-threads={threads}"),
        format!("-ignore-filename-regex={}", foreign_sources_regex()),
    ]
}

fn export_profile(
    context: &CaptureContext<'_>,
    profdata: &Path,
    profraw: &Path,
    binary: &Path,
) -> Result<serde_json::Value> {
    let merge = Command::new(&context.tools.profdata)
        .args(["merge", "-sparse", &profraw.to_string_lossy(), "-o"])
        .arg(profdata)
        .output()
        .map_err(|e| AnalysisError::Harness(format!("llvm-profdata: {e}")))?;
    if !merge.status.success() {
        return Err(AnalysisError::Harness(format!(
            "llvm-profdata merge: {}",
            String::from_utf8_lossy(&merge.stderr)
        )));
    }

    let export = Command::new(&context.tools.cov)
        .current_dir(context.manifest_dir)
        .args(export_args(binary, profdata))
        .output()
        .map_err(|e| AnalysisError::Harness(format!("llvm-cov: {e}")))?;
    if !export.status.success() {
        return Err(AnalysisError::Harness(format!(
            "llvm-cov export: {}",
            String::from_utf8_lossy(&export.stderr)
        )));
    }

    serde_json::from_slice(&export.stdout).map_err(AnalysisError::from)
}

/// The file llvm-cov's export names, as the path the report knows it by.
///
/// cargo compiles from absolute paths. Bazel compiles from its execution root, so its harnesses name a source
/// of the workspace relatively, and what was generated or fetched for the build under `bazel-out/` or
/// `external/`, which is no source of the crate.
fn source_path(source_root: &Path, exported: &str) -> Option<String> {
    if Path::new(exported).is_absolute() {
        return Some(exported.to_string());
    }
    if exported.starts_with("bazel-out/") || exported.starts_with("external/") {
        return None;
    }
    Some(source_root.join(exported).display().to_string())
}

fn normalize_export(
    exported: &serde_json::Value,
    source_root: &Path,
) -> BTreeMap<String, RustFileCoverageWithRegions> {
    let mut by_file: BTreeMap<String, RustFileCoverageWithRegions> = BTreeMap::new();

    for dataset in exported
        .get("data")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        for function in dataset
            .get("functions")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let mut func_line = u32::MAX;
            // Kept in place when they name no source, since each region refers to its file by position.
            let filenames: Vec<Option<String>> = function
                .get("filenames")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|v| v.as_str().and_then(|name| source_path(source_root, name)))
                        .collect()
                })
                .unwrap_or_default();

            for region in function
                .get("regions")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                let Some(region_arr) = region.as_array() else {
                    continue;
                };
                if region_arr.len() < 8 {
                    continue;
                }
                let file_id = region_arr[5].as_u64().unwrap_or(0) as usize;
                let Some(Some(region_file)) = filenames.get(file_id) else {
                    continue;
                };
                if is_foreign_source(region_file) {
                    continue;
                }
                let kind_idx = region_arr[7].as_u64().unwrap_or(0) as usize;
                let kind = REGION_KINDS
                    .get(kind_idx)
                    .copied()
                    .unwrap_or("code")
                    .to_string();
                let rust_region = RustRegion {
                    start_line: region_arr[0].as_u64().unwrap_or(0) as u32,
                    start_col: region_arr[1].as_u64().unwrap_or(0) as u32,
                    end_line: region_arr[2].as_u64().unwrap_or(0) as u32,
                    end_col: region_arr[3].as_u64().unwrap_or(0) as u32,
                    count: region_arr[4].as_u64().unwrap_or(0) as u32,
                    kind: kind.clone(),
                };
                let start_line = rust_region.start_line;
                let entry = by_file.entry(region_file.clone()).or_default();
                entry.regions.push(rust_region);
                if kind == "code" || kind == "branch" {
                    func_line = func_line.min(start_line);
                }
            }

            if func_line == u32::MAX {
                continue;
            }
            let Some(Some(primary)) = filenames.first() else {
                continue;
            };
            if is_foreign_source(primary) {
                continue;
            }
            let entry = by_file.entry(primary.clone()).or_default();
            let name = function
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let count = function.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let key = func_line.to_string();
            let record = RustFunctionRecord {
                name,
                line: func_line,
                count,
            };
            if let Some(existing) = entry.functions.get_mut(&key) {
                existing.count = existing.count.max(count);
            } else {
                entry.functions.insert(key, record);
            }
        }
    }

    by_file
}

#[derive(Default)]
struct RustFileCoverageWithRegions {
    regions: Vec<RustRegion>,
    functions: BTreeMap<String, RustFunctionRecord>,
}

fn split_executed(
    regions: &BTreeMap<String, RustFileCoverageWithRegions>,
    denominator: &mut BTreeMap<String, DenominatorFile>,
) -> BTreeMap<String, PerTestRustFile> {
    let mut executed = BTreeMap::new();
    for (file, file_data) in regions {
        let known = denominator.entry(file.clone()).or_default();
        for region in &file_data.regions {
            known.regions.insert(region_key(region), region.clone());
        }
        for record in file_data.functions.values() {
            let key = record.line.to_string();
            let prev = known.functions.get(&key).map(|r| r.count).unwrap_or(0);
            known.functions.insert(
                key,
                RustFunctionRecord {
                    name: record.name.clone(),
                    line: record.line,
                    count: prev.max(record.count),
                },
            );
        }
        let hits: Vec<RustRegion> = file_data
            .regions
            .iter()
            .filter(|r| r.count > 0)
            .cloned()
            .collect();
        if !hits.is_empty() {
            executed.insert(file.clone(), PerTestRustFile { regions: hits });
        }
    }
    executed
}

fn write_denominator(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
    denominator: &BTreeMap<String, DenominatorFile>,
) -> Result<()> {
    let final_map: BTreeMap<String, RustFileCoverage> = denominator
        .iter()
        .map(|(file, data)| {
            (
                file.clone(),
                RustFileCoverage {
                    regions: data.regions.values().cloned().collect(),
                    functions: data.functions.values().cloned().collect(),
                },
            )
        })
        .collect();
    let path = coverage_dir.join("rust-coverage-final.json");
    fs.write(&path, serde_json::to_string_pretty(&final_map)?.as_bytes())?;
    Ok(())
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

    #[test]
    fn export_is_told_how_many_threads_it_may_use() {
        let args = export_args_with(Path::new("/t/bin"), Path::new("/t/x.profdata"), 8);
        assert!(
            args.iter().any(|a| a == "-num-threads=8"),
            "llvm-cov renders single-threaded otherwise: 25s vs 5s per test"
        );
    }

    /// An export of one covered line in each of `files`.
    fn an_export_of(files: &[&str]) -> serde_json::Value {
        let functions: Vec<_> = files
            .iter()
            .map(|file| {
                serde_json::json!({
                    "name": "f",
                    "count": 1,
                    "filenames": [file],
                    "regions": [[3, 1, 4, 2, 1, 0, 0, 0]],
                })
            })
            .collect();
        serde_json::json!({"data": [{"functions": functions}]})
    }

    fn files_named_by(exported: &serde_json::Value) -> Vec<String> {
        normalize_export(exported, Path::new("/work"))
            .into_keys()
            .collect()
    }

    #[test]
    fn a_relative_source_is_named_by_its_place_in_the_workspace() {
        // Given: how a harness Bazel built names its sources
        let exported = an_export_of(&["packages/tddy-core/src/lib.rs"]);

        // When
        let files = files_named_by(&exported);

        // Then
        assert_eq!(files, ["/work/packages/tddy-core/src/lib.rs"]);
    }

    #[test]
    fn an_absolute_source_keeps_its_name() {
        // Given: how a harness cargo built names its sources
        let exported = an_export_of(&["/repo/packages/tddy-core/src/lib.rs"]);

        // When
        let files = files_named_by(&exported);

        // Then
        assert_eq!(files, ["/repo/packages/tddy-core/src/lib.rs"]);
    }

    #[test]
    fn what_bazel_generated_or_fetched_for_the_build_is_no_source_of_the_crate() {
        // Given
        let exported = an_export_of(&[
            "bazel-out/k8-fastbuild/bin/packages/tddy-core/gen.rs",
            "external/rules_rust++crate+crates__serde-1.0.0/src/lib.rs",
        ]);

        // When
        let files = files_named_by(&exported);

        // Then
        assert_eq!(files, Vec::<String>::new());
    }

    // ---- gap 4: `llvm-cov export` needs the instrumented binary ----

    #[test]
    fn export_names_the_instrumented_binary_as_its_object_file() {
        let args = export_args_with(
            Path::new("/t/deps/daemon-abc"),
            Path::new("/t/x.profdata"),
            4,
        );
        let export_at = args
            .iter()
            .position(|a| a == "export")
            .expect("export verb");
        assert_eq!(
            args.get(export_at + 1).map(String::as_str),
            Some("/t/deps/daemon-abc"),
            "llvm-cov export takes the object file positionally; without it \
             it fails with `No filenames specified!`"
        );
    }

    #[test]
    fn export_passes_the_merged_profile() {
        let args = export_args_with(Path::new("/t/bin"), Path::new("/t/x.profdata"), 4);
        let flag = args
            .iter()
            .position(|a| a == "-instr-profile")
            .expect("-instr-profile");
        assert_eq!(
            args.get(flag + 1).map(String::as_str),
            Some("/t/x.profdata")
        );
    }

    // ---- gap 5: the foreign-source filter must actually match cargo paths ----

    #[test]
    fn vendored_dependency_sources_are_foreign() {
        // The default CARGO_HOME is `~/.cargo`, so the registry path contains
        // `/.cargo/registry/` — a pattern anchored at `/cargo/` never fires.
        for path in [
            "/Users/dev/.cargo/registry/src/index.crates.io-1/anyhow-1.0.102/src/chain.rs",
            "/home/dev/.cargo/git/checkouts/livekit-abc/src/room.rs",
            "/usr/local/cargo/registry/src/index/serde-1.0.0/src/lib.rs",
            "/rustc/9b00956e56009bab2aa15d7bff10916599e3d6d6/library/core/src/option.rs",
            "/work/repo/target/debug/build/tddy-daemon-123/out/gen.rs",
        ] {
            assert!(is_foreign_source(path), "should be filtered out: {path}");
        }
    }

    #[test]
    fn crate_sources_are_not_foreign() {
        for path in [
            "/work/repo/packages/tddy-daemon/src/connection_service.rs",
            "/work/repo/packages/tddy-daemon/tests/acceptance_daemon.rs",
            "/work/cargo-cult/src/lib.rs",
        ] {
            assert!(!is_foreign_source(path), "should be analyzed: {path}");
        }
    }

    #[test]
    fn the_ignore_regex_is_built_from_the_same_markers_as_the_predicate() {
        let regex = foreign_sources_regex();
        for marker in FOREIGN_SOURCE_MARKERS {
            assert!(regex.contains(marker), "regex must carry marker {marker}");
        }
    }
}
