//! A compile check through Bazel, and the compiler's diagnostics out of it.
//!
//! A build that fails passes the failed actions' diagnostics on to Bazel's stderr, as rustc's own json.
//! A build that passes says nothing reliable there — an action Bazel did not run again prints nothing —
//! so its diagnostics are read from the files beside the outputs: rules_rust writes `<output>.rustc-output`
//! as an output of each compile. Which of them belong to the touched targets, and which compilation units
//! share a crate root, is what an action query answers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use super::{run_to_end, CheckOutput, Checking, Finished, Wanted};
use crate::runner::tidy::diagnostics::{parse_rustc, short_lines, Diagnostic};
use crate::rust_build::{bazel_patterns, diagnostic_flags};
use crate::{RestructureError, Result, RustBuild, TouchedPackage};

/// The format diagnostics are read in.
const JSON: &str = "json";

/// The extension of the file rules_rust writes a compile's diagnostics to.
const DIAGNOSTICS_FILE: &str = ".rustc-output";

/// `bazel build` over every target of `packages`.
pub(super) fn check(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    wanted: Wanted,
) -> Result<CheckOutput> {
    let checked = RustBuild::Bazel.described_check(packages);
    let build = RustBuild::Bazel.check_command(packages, JSON);
    let finished = bazel(checking, &build.arguments, &checked)?;
    let succeeded = finished.status.success();
    let diagnostics = match (succeeded, wanted) {
        (true, Wanted::Verdict) => Vec::new(),
        (true, Wanted::Diagnostics) => filed_diagnostics(checking, packages)?,
        (false, _) => parse_rustc(&finished.stderr, 1),
    };
    let said = short_lines(&diagnostics).join("\n");
    let errors = if succeeded {
        String::new()
    } else {
        errors(&diagnostics, &finished.stderr)
    };
    Ok(CheckOutput {
        checked,
        succeeded,
        diagnostics,
        errors,
        said,
    })
}

/// The compiler's errors of a failed build, one per line; where it named none — a label that does not
/// exist, a dependency that is not declared — Bazel's own `ERROR:` lines, and failing those, everything
/// it wrote.
fn errors(diagnostics: &[Diagnostic], stderr: &str) -> String {
    let compiler: Vec<String> = short_lines(diagnostics)
        .into_iter()
        .filter(|line| line.starts_with("error") || line.contains(": error"))
        .collect();
    if !compiler.is_empty() {
        return compiler.join("\n");
    }
    let bazel: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("ERROR:"))
        .collect();
    if bazel.is_empty() {
        stderr.trim().to_string()
    } else {
        bazel.join("\n")
    }
}

/// Run Bazel with `arguments` to its end.
fn bazel(checking: &Checking<'_>, arguments: &[String], waiting_on: &str) -> Result<Finished> {
    let command = checking
        .bazel
        .command(checking.spawns, checking.fs, checking.root, arguments)?;
    run_to_end(
        checking,
        command,
        waiting_on,
        "the run cannot see what Bazel's server is doing",
    )
}

/// What Bazel writes to stdout for `arguments`, refusing when it fails.
fn answer(checking: &Checking<'_>, arguments: &[String]) -> Result<String> {
    let asked = format!("bazel {}", arguments.join(" "));
    let finished = bazel(checking, arguments, &asked)?;
    if finished.status.success() {
        return Ok(finished.stdout);
    }
    Err(RestructureError::BuildUnavailable(format!(
        "`{asked}` failed:\n{}",
        finished.stderr.trim()
    )))
}

/// One compile: the crate root rustc was given, and the diagnostics file it wrote, relative to Bazel's
/// execution root.
#[derive(Debug, PartialEq, Eq)]
struct Compile {
    crate_root: String,
    diagnostics: String,
}

/// The diagnostics of a build that passed, over every target of `packages`.
fn filed_diagnostics(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
) -> Result<Vec<Diagnostic>> {
    let compiles = compiles_in(&answer(checking, &action_query(packages))?)?;
    let execution_root = PathBuf::from(
        answer(
            checking,
            &["info".to_string(), "execution_root".to_string()],
        )?
        .trim(),
    );
    let mut units: BTreeMap<&str, usize> = BTreeMap::new();
    for compile in &compiles {
        *units.entry(&compile.crate_root).or_default() += 1;
    }
    let mut diagnostics = Vec::new();
    for compile in &compiles {
        let file = execution_root.join(&compile.diagnostics);
        let said = checking.fs.read_to_string(&file).map_err(|error| {
            RestructureError::BuildUnavailable(format!(
                "Bazel built the targets and its diagnostics file {} cannot be read: {error}",
                file.display()
            ))
        })?;
        diagnostics.extend(parse_rustc(&said, units[compile.crate_root.as_str()]));
    }
    Ok(diagnostics)
}

/// The targets of `packages` as a query names them.
fn union_of(packages: &BTreeSet<TouchedPackage>) -> String {
    format!("({})", bazel_patterns(packages).join(" + "))
}

/// The files of `written` that no target a build of `packages` compiles lists as a source: the build
/// passes whatever they hold.
pub(super) fn not_built(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    written: &[String],
) -> Result<Vec<String>> {
    let targets = union_of(packages);
    // What a build of the targets compiles: each but the `manual` ones, and everything they depend on.
    let listed = answer(
        checking,
        &[
            "query".to_string(),
            "--output=label".to_string(),
            format!(
                "labels(srcs, kind(\"rust_.* rule\", deps({targets} except attr(tags, \"\\bmanual\\b\", {targets}))))"
            ),
        ],
    )?;
    let listed: BTreeSet<String> = listed.lines().filter_map(source_path).collect();
    Ok(written
        .iter()
        .filter(|file| !listed.contains(*file))
        .cloned()
        .collect())
}

/// The workspace-relative path of the source file `label` names; `None` for another repository's.
fn source_path(label: &str) -> Option<String> {
    let (package, file) = label.trim().strip_prefix("//")?.split_once(':')?;
    Some(if package.is_empty() {
        file.to_string()
    } else {
        format!("{package}/{file}")
    })
}

/// The query for the compiles of every target of `packages`. A `manual` target — a build script's own
/// binary — is left out: a build over the patterns does not build it for the target platform.
fn action_query(packages: &BTreeSet<TouchedPackage>) -> Vec<String> {
    let targets = union_of(packages);
    let mut arguments = vec!["aquery".to_string()];
    arguments.extend(diagnostic_flags(JSON));
    arguments.push("--output=jsonproto".to_string());
    arguments.push(format!(
        "mnemonic(\"Rustc\", {targets} except attr(tags, \"\\bmanual\\b\", {targets}))"
    ));
    arguments
}

/// The compiles an `aquery --output=jsonproto` answer lists.
fn compiles_in(answer: &str) -> Result<Vec<Compile>> {
    let unreadable = |why: &str| {
        RestructureError::BuildUnavailable(format!("Bazel's action query cannot be read: {why}"))
    };
    let graph: Value =
        serde_json::from_str(answer).map_err(|error| unreadable(&error.to_string()))?;
    let outputs = output_paths(&graph);
    let mut compiles = Vec::new();
    for action in array_of(&graph["actions"]) {
        let arguments: Vec<&str> = array_of(&action["arguments"])
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let crate_root = arguments
            .iter()
            .skip_while(|argument| **argument != "--")
            .find(|argument| argument.ends_with(".rs"))
            .ok_or_else(|| unreadable("a compile names no crate root"))?;
        let diagnostics = array_of(&action["outputIds"])
            .iter()
            .filter_map(|id| outputs.get(&id.as_u64()?))
            .find(|path| path.ends_with(DIAGNOSTICS_FILE))
            .ok_or_else(|| unreadable("a compile writes no diagnostics file"))?;
        compiles.push(Compile {
            crate_root: crate_root.to_string(),
            diagnostics: diagnostics.clone(),
        });
    }
    Ok(compiles)
}

/// Every artifact's path, by its id: an artifact names a path fragment, and a fragment its parent.
fn output_paths(graph: &Value) -> BTreeMap<u64, String> {
    let fragments: BTreeMap<u64, (&str, Option<u64>)> = array_of(&graph["pathFragments"])
        .iter()
        .filter_map(|fragment| {
            let label = fragment["label"].as_str()?;
            Some((
                fragment["id"].as_u64()?,
                (label, fragment["parentId"].as_u64()),
            ))
        })
        .collect();
    let path_of = |mut at: Option<u64>| {
        let mut labels = Vec::new();
        while let Some((label, parent)) = at.and_then(|id| fragments.get(&id)) {
            labels.push(*label);
            at = *parent;
        }
        labels.reverse();
        labels.join("/")
    };
    array_of(&graph["artifacts"])
        .iter()
        .filter_map(|artifact| {
            Some((
                artifact["id"].as_u64()?,
                path_of(artifact["pathFragmentId"].as_u64()),
            ))
        })
        .collect()
}

fn array_of(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}
