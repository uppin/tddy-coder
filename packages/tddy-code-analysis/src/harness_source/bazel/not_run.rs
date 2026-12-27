//! What a capture says about the tests of a crate that it does not run as `cargo test` would: none is left
//! out without being named.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::Target;
use crate::error::Result;
use crate::harness_source::{list_tests, TestHarness};

/// The tags that say how Bazel treats a target, as opposed to what the host has to offer it.
const TREATMENT_TAGS: [&str; 4] = ["external", "manual", "no-sandbox", "nonhermetic"];

/// One line for each thing to know about what `targets` leave out of a capture of `package`, or run outside
/// Bazel's sandbox.
pub(super) fn notices(
    fs: &dyn tddy_fs_contract::Fs,
    manifest_dir: &Path,
    package: &str,
    targets: &[Target],
    incompatible: &[&Target],
    runnable: &[&Target],
    harnesses: &[TestHarness],
) -> Result<Vec<String>> {
    let mut notices: Vec<String> = incompatible
        .iter()
        .map(|target| {
            format!(
                "not run: {}, which Bazel says is incompatible with this platform",
                target.label
            )
        })
        .collect();
    notices.extend(runnable.iter().filter_map(|target| host_notice(target)));
    for source in sources_no_target_builds(fs, manifest_dir, package, targets)? {
        notices.push(format!(
            "not run: {source}, which no rust_test target of {package} builds"
        ));
    }
    for test in tests_the_arguments_leave_out(harnesses)? {
        notices.push(format!(
            "not run: {test}, which the arguments of its Bazel target leave out"
        ));
    }
    Ok(notices)
}

fn host_notice(target: &Target) -> Option<String> {
    if !target.tagged("nonhermetic") {
        return None;
    }
    let needs: Vec<&str> = target
        .tags
        .iter()
        .map(String::as_str)
        .filter(|tag| !TREATMENT_TAGS.contains(tag))
        .collect();
    let needs = if needs.is_empty() {
        String::new()
    } else {
        format!("; it needs: {}", needs.join(", "))
    };
    Some(format!(
        "{} runs on this host, outside Bazel's sandbox{needs}",
        target.label
    ))
}

/// The sources cargo would test that no target of the package compiles into a harness, relative to the crate.
fn sources_no_target_builds(
    fs: &dyn tddy_fs_contract::Fs,
    manifest_dir: &Path,
    package: &str,
    targets: &[Target],
) -> Result<Vec<String>> {
    let prefix = format!("{package}:");
    let built: BTreeSet<&str> = targets
        .iter()
        .filter_map(|target| target.crate_root.as_deref()?.strip_prefix(&prefix))
        .collect();
    // With no unit-test target, the library's own tests are as unbuilt as a binary's.
    let library_tested = targets.iter().any(|target| target.tests_a_crate);

    let mut unbuilt = Vec::new();
    for path in rust_sources_under(fs, &manifest_dir.join("tests"))?
        .into_iter()
        .chain(rust_sources_under(fs, &manifest_dir.join("src"))?)
    {
        let relative = path
            .strip_prefix(manifest_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        let segments: Vec<&str> = relative.split('/').collect();
        let cargo_would_test_it = match segments.as_slice() {
            // An integration test: `tests/<name>.rs` or `tests/<name>/main.rs`.
            ["tests", _] | ["tests", _, "main.rs"] => true,
            ["src", "main.rs"] | ["src", "bin", ..] => holds_tests(fs, &path)?,
            ["src", ..] => !library_tested && holds_tests(fs, &path)?,
            _ => false,
        };
        if cargo_would_test_it && !built.contains(relative.as_str()) {
            unbuilt.push(if relative.starts_with("src/") {
                format!("the tests in {relative}")
            } else {
                relative
            });
        }
    }
    Ok(unbuilt)
}

fn holds_tests(fs: &dyn tddy_fs_contract::Fs, source: &Path) -> Result<bool> {
    let text = fs.read_to_string(source)?;
    Ok(["#[test]", "#[cfg(test)]", "::test]", "#[rstest"]
        .iter()
        .any(|marker| text.contains(marker)))
}

/// The `.rs` files of `directory` and below, or none when there is no such directory.
fn rust_sources_under(fs: &dyn tddy_fs_contract::Fs, directory: &Path) -> Result<Vec<PathBuf>> {
    if !fs.exists(directory) {
        return Ok(Vec::new());
    }
    let mut sources = Vec::new();
    for path in fs.read_dir(directory)? {
        if fs.metadata_follow(&path)?.kind == tddy_fs_contract::FsKind::Dir {
            sources.extend(rust_sources_under(fs, &path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            sources.push(path);
        }
    }
    Ok(sources)
}

/// The tests a target's arguments filter out of its harness that no other harness runs.
fn tests_the_arguments_leave_out(harnesses: &[TestHarness]) -> Result<BTreeSet<String>> {
    let mut all = BTreeSet::new();
    let mut run = BTreeSet::new();
    for harness in harnesses
        .iter()
        .filter(|harness| !harness.filters.is_empty())
    {
        all.extend(list_tests(harness, &[])?);
        run.extend(list_tests(harness, &harness.filters)?);
    }
    Ok(all.difference(&run).cloned().collect())
}
