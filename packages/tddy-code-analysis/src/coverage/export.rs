//! What becomes of one test's profile: `llvm-profdata` merges it, `llvm-cov` exports it, and the export is
//! read into the regions and functions of the crate's own sources.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use super::{region_key, CaptureContext, PerTestRustFile, RustRegion};
use crate::crap::{RustFileCoverage, RustFunctionRecord};
use crate::error::{AnalysisError, Result};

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

#[derive(Default)]
pub(super) struct DenominatorFile {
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

pub(super) fn export_profile(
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

pub(super) fn normalize_export(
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
pub(super) struct RustFileCoverageWithRegions {
    regions: Vec<RustRegion>,
    functions: BTreeMap<String, RustFunctionRecord>,
}

pub(super) fn split_executed(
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

pub(super) fn write_denominator(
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
