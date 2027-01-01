//! Whether the tree an `apply` starts from, and the one it leaves, compile.
//!
//! An operation the engine accepts can still leave source the compiler rejects: rust-analyzer's
//! "extract into function" copied early returns into functions of another return type, and plan 10
//! of the lifecycle destructure reported "applied 6 of 6" over seven `E0308`s. So an apply ends by
//! asking the compiler, over every package it touched, and a tree that does not compile is a failed
//! run.
//!
//! **`--all-targets`.** A move re-points imports that test targets use, and a moved test binary is
//! a test target: a check of the library alone passes over exactly the breakage these operations
//! cause, and CI then finds it. The cost is checking the touched packages' tests and dev
//! dependencies — `check`, not `build`, and only those packages.
//!
//! **The workspace's own build system.** A workspace with a `MODULE.bazel` is checked with
//! `bazel build //<package>/...` instead, and never with cargo ([`RustBuild`]).
//!
//! **Why a baseline.** Afterwards, a failure the plan caused and one that was already there look
//! the same. A fresh run therefore checks the packages the plan names first, and refuses to write
//! anything into a tree that does not compile — saying so, so it is not mistaken for the plan's
//! doing.
//!
//! **Cancellable.** A check of a few packages' test targets takes minutes on a cold cache, and the
//! run's cancellation token is how its caller says it has stopped waiting — so the check is polled
//! against that token and killed when it fires, rather than left to run out on its own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::apply::touched_paths;
use crate::crate_move::{declared_package_name, normalized, Destination};
use crate::journal::Journal;
use crate::plan::RefactorKind;
use crate::{Plan, RestructureError, Result, TouchedPackage};

use super::tidy::{tidy, Tidied, Tidying};
use super::{Options, StatePaths};

mod build_check;

use build_check::name_what_was_not_compiled;
pub(super) use build_check::{failing_check, run_check, Checking, Rejection, Wanted};

/// The packages a fresh apply's baseline check covers: those owning every file the plan
/// names (its snapshot and its anchors), and the destination crate of each cross-crate move.
///
/// A destination counts because a move writes into it, so a failure already there would otherwise
/// surface after the apply and be blamed on the plan. A `to` with no manifest adds nothing and
/// raises nothing here — that is a crate the move creates, and there is nothing to check before it
/// exists. A manifest that is there but cannot be read, or declares no package, is refused.
pub(super) fn baseline_packages(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    plan: &Plan,
) -> Result<BTreeSet<TouchedPackage>> {
    let named = plan
        .snapshot
        .keys()
        .cloned()
        .chain(plan.ops.iter().map(|op| op.anchor.file().to_string()));
    let mut packages = owning_packages(fs, root, named)?;
    let destinations = plan
        .ops
        .iter()
        .filter(|op| op.op.moves_across_crates() || op.op == RefactorKind::MoveTestBinaryToCrate)
        .filter_map(|op| op.to.as_deref());
    for to in destinations {
        match destination_package(fs, root, to)? {
            Some(package) => packages.extend([package]),
            None => packages.extend(package_of_an_interface(fs, root, to)?),
        }
    }
    Ok(packages)
}

/// The package the interface `to` belongs to: an interface has a build file and no manifest, and its
/// package's build covers it, before the move creates it as after. None for a crate the move creates,
/// which has neither yet.
fn package_of_an_interface(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    to: &str,
) -> Result<BTreeSet<TouchedPackage>> {
    let build_files = crate::rust_build::BUILD_FILES
        .iter()
        .map(|name| format!("{}/{name}", to.trim_end_matches('/')))
        .chain(
            to.strip_suffix("/api")
                .map(|above| format!("{above}/Cargo.toml")),
        )
        .filter(|file| fs.metadata_follow(&root.join(file)).is_ok());
    owning_packages(fs, root, build_files)
}

/// The package `to`'s manifest declares, `None` when `to` has no manifest yet.
///
/// Only a missing manifest is passed over: one that cannot be read or declares no `[package] name`
/// is [`Destination::read_on`]'s refusal, not a destination to leave out of the baseline.
fn destination_package(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    to: &str,
) -> Result<Option<TouchedPackage>> {
    match fs.metadata_follow(&root.join(to).join("Cargo.toml")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Destination::read_on(fs, root, to).map(|destination| {
            Some(TouchedPackage {
                name: destination.package,
                directory: PathBuf::from(normalized(to)),
            })
        }),
    }
}

/// Refuse a fresh, writing run whose tree does not compile before the plan touches it.
///
/// Checked over [`baseline_packages`]: the packages owning every file the plan names, and every
/// cross-crate move's destination — the packages whose failure afterwards would otherwise be
/// blamed on it.
///
/// Skipped for a dry run, which writes nothing, and for a run continuing a journal (`--resume`,
/// `--from`): that tree already holds the earlier run's edits, so a baseline would judge the plan's
/// own partial work, and [`refuse_a_broken_result`] checks everything the journal records anyway —
/// the same line [`super::open_run`] draws for the snapshot.
pub fn refuse_a_broken_baseline(
    root: &Path,
    plan: &Plan,
    options: &Options,
    cancel: &CancellationToken,
) -> Result<()> {
    if options.dry_run || options.continues_a_journal() {
        return Ok(());
    }
    let packages = baseline_packages(&*options.fs, root, plan)?;

    match failing_check(&Checking::of(root, options, cancel), &packages)? {
        None => Ok(()),
        Some(Rejection {
            checked, errors, ..
        }) => Err(RestructureError::BaselineDoesNotCompile { checked, errors }),
    }
}

/// Fail a writing run whose tree does not compile after its operations.
///
/// Over the packages owning every file the journal records a completed edit to — this run's and,
/// for a resumed run, the earlier ones' — since those are the edits the tree now holds. The edits
/// stay applied: the error says how to roll them back.
///
/// A check cancelled here leaves the same edits behind, uncompiled, so the run's progress sink is
/// told so before the cancellation is returned — the cancellation alone would read as though
/// nothing had happened.
pub fn refuse_a_broken_result(
    root: &Path,
    options: &Options,
    run: AppliedRun<'_>,
    cancel: &CancellationToken,
) -> Result<()> {
    let AppliedRun {
        journal,
        paths,
        applied,
        total,
    } = run;
    if options.dry_run || applied == 0 {
        return Ok(());
    }
    let touched = completed_edit_paths(journal);
    let packages = owning_packages(&*options.fs, root, touched.iter().cloned())?;

    let checked = failing_check(&Checking::of(root, options, cancel), &packages);
    if matches!(checked, Err(RestructureError::CallerStopped)) {
        (options.progress)(&format!(
            "compile check cancelled: {applied} of {total} operation(s) are on disk and in the \
             journal, and were not checked to compile"
        ));
    }
    let broken = match checked? {
        None => tidy_a_complete_run(root, options, (applied, total), &touched, &packages, cancel)?,
        Some(rejection) => Some(untidied(rejection, &touched)),
    };
    match broken {
        None => name_what_was_not_compiled(
            &Checking::of(root, options, cancel),
            &packages,
            &touched,
            &options.account,
        ),
        Some((checked, errors)) => Err(RestructureError::AppliedTreeDoesNotCompile {
            applied,
            total,
            checked,
            touched: touched.into_iter().collect::<Vec<_>>().join(", "),
            journal: paths
                .journal
                .parent()
                .unwrap_or(&paths.journal)
                .display()
                .to_string(),
            errors,
        }),
    }
}

/// The check and errors of a failed result check, led by what it says about the tidy it kept from
/// running.
fn untidied(rejection: Rejection, touched: &BTreeSet<String>) -> (String, String) {
    let note = untidied_note(&rejection.said, touched);
    (rejection.checked, format!("{note}{}", rejection.errors))
}

/// What a failed result check says about the tidy it kept from running: that the written files were
/// neither tidied nor formatted, and how many `unused import` warnings the failing check reported in
/// them (`said` is the check's `short` lines, `touched` the files the run wrote). One line ending
/// in a newline, written ahead of the compiler's errors.
fn untidied_note(said: &str, touched: &BTreeSet<String>) -> String {
    let left = said
        .lines()
        .filter(|line| {
            let Some((place, warning)) = line.split_once(": warning: ") else {
                return false;
            };
            let file = place.rsplitn(3, ':').nth(2).unwrap_or(place);
            warning.starts_with("unused import") && touched.iter().any(|path| file.ends_with(path))
        })
        .count();
    format!(
        "the tidy did not run, so the written files were neither tidied nor formatted; the failing \
         check reported {left} `unused import` warning(s) in them\n"
    )
}

/// Tidy the tree of a run that applied **every** operation, returning the check and errors when
/// the tidied tree no longer compiles.
///
/// Only a complete run: tidying rewrites files, and a later operation's anchors are read against
/// the tree the earlier ones left, so a run stopped early (`--stop-after`) must leave its files
/// exactly as the operations wrote them.
fn tidy_a_complete_run(
    root: &Path,
    options: &Options,
    (applied, total): (usize, usize),
    touched: &BTreeSet<String>,
    packages: &BTreeSet<TouchedPackage>,
    cancel: &CancellationToken,
) -> Result<Option<(String, String)>> {
    if applied != total {
        return Ok(None);
    }
    let tidying = Tidying {
        root,
        fs: &*options.fs,
        packages,
        touched,
        progress: &options.progress,
        cancel,
        spawns: &options.spawns,
        bazel: &options.bazel,
    };
    match tidy(&tidying)? {
        Tidied::Compiles => Ok(None),
        Tidied::Broken { checked, errors } => Ok(Some((checked, errors))),
    }
}

/// Every file a completed edit in the journal touched.
pub(super) fn completed_edit_paths(journal: &Journal) -> BTreeSet<String> {
    journal
        .completed()
        .filter_map(|record| record.edit.as_ref())
        .flat_map(touched_paths)
        .collect()
}

/// What a writing run leaves for [`refuse_a_broken_result`] to judge: the journal of its edits,
/// where that journal lives, and how far through the plan it got.
pub struct AppliedRun<'a> {
    pub journal: &'a Journal,
    pub paths: &'a StatePaths,
    /// Operations applied, this run's and any earlier run's it continued.
    pub applied: usize,
    /// Operations in the plan.
    pub total: usize,
}

/// The package of the nearest manifest above each file, within `root`: its `[package] name` and the
/// directory, relative to `root`, that the manifest is in.
///
/// Walked from the file's directory rather than read from `cargo metadata`, because a file a move
/// just renamed away no longer exists — its directory usually still does, and a manifest above it
/// certainly does. A file no package owns is compiled by nothing, so it adds nothing to check.
pub(super) fn owning_packages(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    files: impl Iterator<Item = String>,
) -> Result<BTreeSet<TouchedPackage>> {
    let mut packages = BTreeSet::new();
    for file in files {
        let mut directory = root.join(&file);
        while directory.pop() && directory.starts_with(root) {
            let manifest = directory.join("Cargo.toml");
            if fs
                .metadata_follow(&manifest)
                .map(|m| m.kind != tddy_fs_contract::FsKind::File)
                .unwrap_or(true)
            {
                continue;
            }
            if let Some(name) = declared_package_name(&fs.read_to_string(&manifest)?) {
                packages.insert(TouchedPackage {
                    name: name.to_string(),
                    directory: directory
                        .strip_prefix(root)
                        .unwrap_or(&directory)
                        .to_path_buf(),
                });
                break;
            }
        }
    }
    Ok(packages)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace holding only the `origin` crate, with a test binary a plan can name.
    fn a_workspace_with_only_the_origin_crate() -> tempfile::TempDir {
        let workspace = tempfile::tempdir().expect("a temporary workspace");
        let root = workspace.path();
        std::fs::create_dir_all(root.join("crates/origin/tests")).expect("tests");
        std::fs::write(
            root.join("crates/origin/Cargo.toml"),
            "[package]\nname = \"origin\"\nversion = \"0.1.0\"\n",
        )
        .expect("the manifest");
        std::fs::write(
            root.join("crates/origin/tests/golden.rs"),
            "#[test]\nfn t() {}\n",
        )
        .expect("the test binary");
        workspace
    }

    fn a_package(name: &str) -> TouchedPackage {
        TouchedPackage {
            name: name.to_string(),
            directory: PathBuf::from("crates").join(name),
        }
    }

    /// `#reshape` 9/19: a destination a move will create has no manifest yet, and so nothing to
    /// check before the move — it adds no package and raises nothing.
    #[test]
    fn a_destination_without_a_manifest_adds_no_package_to_the_baseline() {
        // Given a test-binary move to a crate directory that does not exist yet
        let workspace = a_workspace_with_only_the_origin_crate();
        let plan = Plan::parse(
            "{\"v\":1,\"snapshot\":{}}\n\
             {\"op\":\"move_test_binary_to_crate\",\"anchor\":{\"kind\":\"symbol\",\
             \"file\":\"crates/origin/tests/golden.rs\",\"path\":\"golden\"},\
             \"to\":\"crates/not-yet\"}\n",
        )
        .expect("the plan parses");

        // When the baseline's packages are read
        let packages = baseline_packages(&tddy_fs_testing::DiskFs, workspace.path(), &plan)
            .expect("the packages are read");

        // Then only the origin is checked, named with the directory its manifest is in
        assert_eq!(packages, BTreeSet::from([a_package("origin")]));
    }

    /// A destination that exists but whose manifest names no package is not a crate the move
    /// creates, so the baseline does not quietly leave it out.
    #[test]
    fn an_interface_destination_adds_the_package_it_belongs_to() {
        // Given a crate whose interface only a build file describes
        let workspace = a_workspace_with_only_the_origin_crate();
        let interface = workspace.path().join("crates/other/api");
        std::fs::create_dir_all(&interface).expect("the interface");
        std::fs::write(interface.join("BUILD.bazel"), "").expect("its build file");
        std::fs::write(
            workspace.path().join("crates/other/Cargo.toml"),
            "[package]\nname = \"other\"\n",
        )
        .expect("the manifest");

        // When a plan moves a module there
        let plan = Plan::parse(
            "{\"v\":1,\"snapshot\":{}}\n\
             {\"op\":\"move_module_to_crate\",\"anchor\":{\"kind\":\"symbol\",\
             \"file\":\"crates/origin/src/prompt.rs\",\"path\":\"prompt\"},\
             \"to\":\"crates/other/api\"}\n",
        )
        .expect("the plan parses");
        let packages = baseline_packages(&tddy_fs_testing::DiskFs, workspace.path(), &plan)
            .expect("the manifests are readable");

        // Then the baseline builds that crate beside the one the module leaves
        let names: Vec<&str> = packages.iter().map(|found| found.name.as_str()).collect();
        assert_eq!(names, vec!["origin", "other"]);
    }

    #[test]
    fn a_destination_whose_manifest_declares_no_package_is_refused() {
        // Given a test-binary move to a directory whose manifest declares no `[package] name`
        let workspace = a_workspace_with_only_the_origin_crate();
        std::fs::create_dir_all(workspace.path().join("crates/destination")).expect("the dir");
        std::fs::write(
            workspace.path().join("crates/destination/Cargo.toml"),
            "[workspace]\nmembers = []\n",
        )
        .expect("the manifest");
        let plan = Plan::parse(
            "{\"v\":1,\"snapshot\":{}}\n\
             {\"op\":\"move_test_binary_to_crate\",\"anchor\":{\"kind\":\"symbol\",\
             \"file\":\"crates/origin/tests/golden.rs\",\"path\":\"golden\"},\
             \"to\":\"crates/destination\"}\n",
        )
        .expect("the plan parses");

        // When the baseline's packages are read
        let refusal = baseline_packages(&tddy_fs_testing::DiskFs, workspace.path(), &plan)
            .expect_err("a manifest naming no package is refused");

        // Then the refusal says the manifest declares no package
        assert!(
            refusal.to_string().contains("declares no `[package] name`"),
            "{refusal}"
        );
    }
}
