use super::super::budget::files_named_by;

use super::super::budget::measured;
use super::read_plan_on;

use super::super::budget::budget_report;

use super::super::rehearsal::rehearsed_lines;

use crate::{crate_move, item_anchor, Anchor, Overlay, Plan};

use crate::registry::Workspace;

use crate::spawn_record::SpawnRecorder;

use super::super::rehearsal::{untracked_move_anchors, Rehearsal};

use crate::item_anchor::{has_item_anchors, plan_file_has_item_anchors_on};

use super::registry_for_static;

use super::registry_with_installed;

use crate::RestructureError;

use super::super::report_drifted_hints;

use super::super::Finding;

use tokio_util::sync::CancellationToken;

use tddy_lsp::client::LspClient;

use std::sync::Arc;

use crate::journal::OpStatus;

use crate::journal::Journal;

use super::super::refuse_repo_scoped_state_on;

use super::super::StatePaths;

use super::super::PlanProgress;

use super::super::SnapshotRewrite;

use crate::Result;

use super::super::Options;

use std::path::Path;

/// Rewrite a plan's snapshot header to the working tree under `root` as it stands.
///
/// Every edit to a snapshotted file invalidates the header, and until this existed recomputing it
/// was a shell pipeline each author had to invent around [`crate::apply::hash_file`] — which is
/// public, and which nothing exposed.
///
/// **Line 1 and nothing else.** The plan is a command log, and a subcommand that rewrote an
/// operation would be editing the author's intent rather than restating what the tree holds. So
/// the operations are carried through as the bytes they arrived as, rather than parsed and
/// re-serialized: a plan is also a file people diff, and a round trip through `serde_json` would
/// renumber its whitespace and reorder its keys for nothing.
///
/// Nothing is written when the header already matches, so a `snapshot` of a current plan leaves
/// its mtime alone.
///
/// Nothing goes to [`Options::progress`] either. That sink carries how far an index has got, and
/// this reads a file and hashes what it names — a run with nothing to wait for has no progress to
/// report, and a line there would be narration about an index that was never consulted.
pub fn snapshot(root: &Path, options: Options) -> Result<SnapshotRewrite> {
    let path = options.plan()?;
    let text = options.fs.read_to_string(&path)?;
    if Plan::starts_with_an_operation(&text) {
        return insert_a_header(&*options.fs, root, path, &text);
    }
    let plan = Plan::parse(&text)?;
    let header = plan.rehashed_header_on(&*options.fs, root)?;

    // The header is the first line that is *not blank*, which is where `Plan::parse` reads it from.
    // Taking "everything before the first newline" instead would rewrite a leading blank line and
    // leave the real header behind to be parsed as an operation.
    let blank: usize = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum();
    let produced = match text[blank..].split_once('\n') {
        Some((_, operations)) => format!("{}{header}\n{operations}", &text[..blank]),
        None => format!("{}{header}", &text[..blank]),
    };

    let rewritten = produced != text;
    if rewritten {
        options.fs.write(&path, produced.as_bytes())?;
    }

    Ok(SnapshotRewrite {
        plan: path.to_string_lossy().to_string(),
        paths: plan.snapshot.len() + plan.files.len(),
        rewritten,
        stale: Vec::new(),
    })
}

/// [`snapshot`] of a plan whose first line is an operation: the header is computed from the files
/// its anchors name and inserted above the first non-blank line, every other byte as it arrived.
fn insert_a_header(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    path: std::path::PathBuf,
    text: &str,
) -> Result<SnapshotRewrite> {
    let plan = Plan::parse_headerless(text)?;
    let header = plan.header_for_anchored_files_on(fs, root)?;
    let blank: usize = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum();
    let produced = format!("{}{header}\n{}", &text[..blank], &text[blank..]);
    fs.write(&path, produced.as_bytes())?;
    Ok(SnapshotRewrite {
        plan: path.to_string_lossy().to_string(),
        paths: plan.anchored_files().len(),
        rewritten: true,
        stale: Vec::new(),
    })
}

/// [`snapshot`], and for a plan with item anchors the anchors are re-resolved too: each hint
/// follows its item through the edits made since the plan was written, and an operation whose item
/// changed or went is reported and left as written ([`rebase_plan_file`]).
///
/// An item anchor is resolved by a language server, so a plan that has any needs `client`; a plan
/// without one is what [`snapshot`] has always handled and asks nothing of it.
pub fn snapshot_resolving(
    root: &Path,
    options: Options,
    client: Option<Arc<LspClient>>,
    cancel: CancellationToken,
) -> Result<SnapshotRewrite> {
    let path = options.plan()?;
    if !plan_file_has_item_anchors_on(&*options.fs, &path) {
        return snapshot(root, options);
    }
    // Item anchors that all lie in files a server-less installed language claims resolve from
    // their text, as an `anchors` on them does.
    let mut registry = match client {
        Some(client) => registry_with_installed(root, client, cancel, &options),
        None if !options.plan_item_anchors_need_a_server() => {
            registry_for_static(options.fs.clone(), root, &options.installed)
        }
        None => {
            return Err(RestructureError::MalformedPlan(
                "snapshot of a plan with item anchors requires a rust-analyzer LSP session".into(),
            ))
        }
    };
    let stale =
        crate::plan_store::rebase_plan_file(options.fs.clone(), root, &path, &mut registry)?;
    let rewrite = snapshot(root, options)?;
    Ok(SnapshotRewrite { stale, ..rewrite })
}

/// How far a plan's journal under `root` got.
///
/// `in_flight` discounts the operations that went on to complete — the journal holds a record of
/// each — and `pending` is what the plan still has left.
pub fn status(root: &Path, options: Options) -> Result<PlanProgress> {
    let plan_path = options.plan()?;
    let plan = read_plan_on(&*options.fs, &plan_path)?;
    status_of_plan(&*options.fs, root, &plan_path, &plan)
}

/// [`status`] of a plan the caller already holds — the daemon's, out of its store — rather than one
/// read from `plan_path`, which still says where the plan's run state is keyed.
pub fn status_of_plan(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    plan_path: &Path,
    plan: &Plan,
) -> Result<PlanProgress> {
    let paths = StatePaths::for_plan(root, plan_path)?;
    refuse_repo_scoped_state_on(fs, root, &paths)?;
    let journal = Journal::load_on(fs, &paths.journal)?;
    let counted = |wanted: OpStatus| {
        journal
            .records_in_force()
            .filter(|record| record.status == wanted)
            .count()
    };
    let completed = counted(OpStatus::Completed);

    Ok(PlanProgress {
        completed,
        in_flight: counted(OpStatus::InFlight).saturating_sub(completed),
        pending: plan.ops.len().saturating_sub(completed),
        failed: counted(OpStatus::Failed),
    })
}

/// Everything wrong with a plan, without writing anything.
///
/// A plan with findings is an `Ok` carrying them, not a refusal: a caller that receives them as
/// values decides for itself what they mean — a front end fails the run, a plan author reads the
/// report, and a host serving the check forwards them. Only a plan that could not be *checked* —
/// one that will not parse, or whose snapshot does not match the tree — is an error.
///
/// The two things a check produces that are not findings go to [`Options::account`]: a deep
/// check's blast-radius survey, which is a cost rather than a defect, and the file-budget report,
/// which is a record of where the tree stands.
pub fn check(
    root: &Path,
    options: Options,
    client: Option<Arc<LspClient>>,
    cancel: CancellationToken,
) -> Result<Vec<Finding>> {
    let plan = read_plan_on(&*options.fs, &options.plan()?)?;
    check_plan(root, plan, options, client, cancel)
}

/// [`check`] of a plan the caller already holds — the daemon's, out of its store — rather than one
/// read from `options.target`.
pub fn check_plan(
    root: &Path,
    plan: Plan,
    options: Options,
    client: Option<Arc<LspClient>>,
    cancel: CancellationToken,
) -> Result<Vec<Finding>> {
    plan.verify_snapshot_on(&*options.fs, root)?;
    report_drifted_hints(&*options.fs, &plan, root, &options.progress);

    let mut registry = if options.deep {
        let client = client.ok_or_else(|| {
            RestructureError::MalformedPlan(
                "deep check requires a rust-analyzer LSP session".into(),
            )
        })?;
        registry_with_installed(root, client, cancel, &options)
    } else {
        registry_for_static(options.fs.clone(), root, &options.installed)
    };
    let mut findings: Vec<Finding> = Vec::new();
    // Resolved before anything reads an anchor, so every check below sees the ranges an apply would
    // act on. A static check has no server to resolve them with, so it cannot vouch for an
    // operation anchored by item: that is a finding for each, not a quiet skip, because a plan of
    // item anchors passing `check` green would be a claim nothing examined.
    let plan = if !has_item_anchors(&plan) {
        plan
    } else if options.deep {
        item_anchor::resolve_item_anchors(&*options.fs, &plan, root, &mut registry)?
    } else {
        // The item anchors of files a language with no server claims are cheap to resolve, so they
        // are, here: what is left names items only a deep check can resolve.
        let plan = lower_server_less_item_anchors(&plan, root, &options)?;
        findings.extend(item_anchor_findings(&*options.fs, &plan, root)?);
        plan
    };
    let mut rehearsal = Rehearsal::new(options.fs.clone());
    let total = plan.ops.len();
    (options.progress)(&format!(
        "check: {total} operation(s){}",
        if options.deep { ", deep" } else { "" }
    ));

    findings.extend(static_move_findings(
        &*options.fs,
        root,
        &plan.ops,
        &options.spawns,
    )?);

    for (index, op) in plan.ops.iter().enumerate() {
        (options.progress)(&format!(
            "op {index} of {total}: static check {:?} in `{}`",
            op.op,
            op.anchor.file()
        ));
        let statics = registry
            .backend_for(Path::new(op.anchor.file()), op.op)?
            .check(
                op,
                &Workspace {
                    root,
                    overlay: &Overlay::new(),
                    fs: &*options.fs,
                },
            )?;
        let statically_sound = statics.is_empty();
        findings.extend(statics.into_iter().map(|detail| Finding {
            operation: index,
            detail,
        }));

        if !options.deep || !statically_sound {
            continue;
        }

        (options.progress)(&format!(
            "op {index} of {total}: deep resolve {:?} in `{}`",
            op.op,
            op.anchor.file()
        ));
        rehearse_op(
            root,
            &options,
            &mut registry,
            &mut findings,
            &mut rehearsal,
            index,
            op,
        )?;
    }

    let findings = one_finding_per_refused_group(&plan, findings);

    if let Some(budget) = options.budget {
        for line in budget_report(
            &measured(&*options.fs, root, &files_named_by(&plan))?,
            budget,
        ) {
            (options.account)(&line);
        }
    }

    Ok(findings)
}

/// Rehearse one operation, account for its lines, and record its refusal as a finding.
fn rehearse_op(
    root: &Path,
    options: &Options,
    registry: &mut crate::BackendRegistry,
    findings: &mut Vec<Finding>,
    rehearsal: &mut Rehearsal,
    index: usize,
    op: &crate::RefactorOp,
) -> Result<()> {
    let rehearsed = rehearsal.rehearse(root, registry, index, op, &options.spawns)?;
    for line in rehearsed_lines(index, &rehearsed) {
        (options.account)(&line);
    }
    if let Some(refusal) = rehearsed.refusal {
        findings.push(Finding {
            operation: index,
            detail: refusal,
        });
    }
    Ok(())
}

/// What the static pass finds wrong with the plan's moves before any server is asked, in the order
/// `check` reports it: the operations that cannot run, then the sets a move would leave half moved.
fn static_move_findings(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    ops: &[crate::plan::RefactorOp],
    spawns: &SpawnRecorder,
) -> Result<Vec<Finding>> {
    let workspace = Workspace {
        root,
        overlay: &Overlay::new(),
        fs,
    };
    // Every member of a cluster operation, not only the module its anchor names — otherwise
    // `check` passes a set one of whose members `apply` then refuses, which is the parity this
    // whole static pass exists to hold. The same parity is why a move of a file git does not
    // track is a finding here: `apply` refuses it before it writes.
    let unrunnable = crate_move::unrunnable(&workspace, ops)?
        .into_iter()
        .chain(untracked_move_anchors(root, ops, spawns)?);
    // Read across the plan rather than per operation: whether a module's siblings come along is a
    // question about the plan, and an operation that is viable on its own is exactly how a
    // mutually-referencing set gets left half moved.
    let stranded = crate_move::stranded_siblings(&workspace, ops)?;
    Ok(unrunnable
        .chain(stranded)
        .map(|(operation, detail)| Finding { operation, detail })
        .collect())
}

/// `findings`, with every group's findings merged into one that names the group.
///
/// A group stands or falls whole, so a refused member refuses the group: reporting one finding per
/// member would read as though each could be fixed and applied alone. The merged finding sits where
/// the group's first finding was, at that member's index, and lists each member's reason.
fn one_finding_per_refused_group(plan: &Plan, findings: Vec<Finding>) -> Vec<Finding> {
    let group_of = |finding: &Finding| {
        plan.ops
            .get(finding.operation)
            .and_then(|op| op.group.as_deref())
    };
    let mut merged: Vec<Finding> = Vec::new();
    let mut position_of_group: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut reasons: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    for finding in &findings {
        let Some(group) = group_of(finding) else {
            merged.push(finding.clone());
            continue;
        };
        reasons
            .entry(group)
            .or_default()
            .push(format!("op {}: {}", finding.operation, finding.detail));
        position_of_group.entry(group).or_insert_with(|| {
            merged.push(Finding {
                operation: finding.operation,
                detail: String::new(),
            });
            merged.len() - 1
        });
    }
    for (group, position) in position_of_group {
        merged[position].detail = format!(
            "group `{group}` is refused whole, because a member of it is: {}",
            reasons[group].join("; ")
        );
    }
    merged
}

/// `plan` with the item anchors of every operation lowered whose item anchors all lie in files a
/// language with no server claims (`Options::installed`, R6), resolved through that language's
/// backend: a stale fingerprint, an absent or an ambiguous item is the check's refusal, as for Rust.
///
/// An operation with any other item anchor is left as written for [`item_anchor_findings`].
fn lower_server_less_item_anchors(plan: &Plan, root: &Path, options: &Options) -> Result<Plan> {
    let mut registry = options.installed.backends_static(root);
    let mut lowered = plan.clone();
    for op in &mut lowered.ops {
        let item_files: Vec<&Path> = op
            .anchors()
            .filter(|anchor| matches!(anchor, Anchor::Item { .. } | Anchor::Items { .. }))
            .map(|anchor| Path::new(anchor.file()))
            .collect();
        if item_files.is_empty()
            || !item_files
                .into_iter()
                .all(|file| options.is_served_without_a_server(file))
        {
            continue;
        }
        let one_op = Plan {
            ops: vec![op.clone()],
            ..plan.clone()
        };
        if let Some(resolved) =
            item_anchor::resolve_item_anchors(&*options.fs, &one_op, root, &mut registry)?
                .ops
                .pop()
        {
            *op = resolved;
        }
    }
    Ok(lowered)
}

/// The findings a static check gives the operations whose anchors name items: what can be
/// verified without a server — that each item lies in the module its file is — and, for an
/// operation that passes, that the rest needs `check --deep`.
///
/// One finding per operation: a refused prefix replaces the deep-check finding rather than joining
/// it. A refusal other than a malformed anchor (a manifest that cannot be read) is the check's own
/// error.
fn item_anchor_findings(
    fs: &dyn tddy_fs_contract::Fs,
    plan: &Plan,
    root: &Path,
) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for (index, op) in plan.ops.iter().enumerate() {
        let names_items = op
            .anchors()
            .any(|anchor| matches!(anchor, Anchor::Item { .. } | Anchor::Items { .. }));
        if !names_items {
            continue;
        }
        let refused = op
            .anchors()
            .map(|anchor| item_anchor::prefix::refuse_a_foreign_prefix(fs, root, anchor))
            .find_map(std::result::Result::err);
        let detail = match refused {
            Some(RestructureError::MalformedPlan(reason)) => reason,
            Some(other) => return Err(other),
            None => format!(
                "{:?} in `{}` anchors by item, which only a deep check can resolve: its module \
                 prefix matches the file, and whether the item is there, unambiguous and unchanged \
                 needs `check --deep`",
                op.op,
                op.anchor.file()
            ),
        };
        findings.push(Finding {
            operation: index,
            detail,
        });
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_SYMBOL_OP: &str = r#"{"op":"rename_symbol","anchor":{"kind":"symbol","file":"src/a.rs","path":"A"},"name":"B"}"#;
    const AN_ITEM_OP: &str = r#"{"op":"extract_method","anchor":{"kind":"item","item":"a::f","file":"src/a.rs","start":{"line":2,"col":5},"end":{"line":3,"col":6},"fingerprint":"sha256:written","hint":{"line":20,"col":5}},"name":"g"}"#;
    const AN_ITEMS_OP: &str = r#"{"op":"extract_module","anchor":{"kind":"items","file":"src/a.rs","items":["a::f"],"fingerprints":["sha256:written"]},"name":"m"}"#;

    /// A workspace holding `plan.jsonl` of the operations given, and the options that name it.
    fn a_workspace_with_a_plan_of(ops: &[&str]) -> (tempfile::TempDir, Options) {
        let root = tempfile::tempdir().unwrap();
        let plan = root.path().join("plan.jsonl");
        std::fs::write(
            &plan,
            format!("{{\"v\":1,\"snapshot\":{{}}}}\n{}\n", ops.join("\n")),
        )
        .unwrap();
        let options = Options {
            command: crate::runner::Command::Snapshot,
            target: Some(plan),
            ..Options::new(tddy_fs_testing::disk_fs())
        };
        (root, options)
    }

    fn snapshotted_without_a_server(
        options: Options,
        root: &Path,
    ) -> std::result::Result<SnapshotRewrite, String> {
        snapshot_resolving(root, options, None, CancellationToken::new())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_plan_with_no_item_anchors_is_snapshotted_without_a_language_server() {
        // Given a plan of a symbol anchor only, and no language server
        let (root, options) = a_workspace_with_a_plan_of(&[A_SYMBOL_OP]);

        // When it is snapshotted
        let rewrite = snapshotted_without_a_server(options, root.path());

        // Then it succeeds and reports no stale operations, because nothing was resolved
        assert_eq!(rewrite.map(|rewrite| rewrite.stale), Ok(Vec::new()));
    }

    #[test]
    fn a_plan_with_an_item_anchor_is_not_snapshotted_without_a_language_server() {
        // Given a plan with an item anchor, and no language server
        let (root, options) = a_workspace_with_a_plan_of(&[A_SYMBOL_OP, AN_ITEM_OP]);
        let before = std::fs::read_to_string(root.path().join("plan.jsonl")).unwrap();

        // When it is snapshotted
        let rewrite = snapshotted_without_a_server(options, root.path());

        // Then it is refused for want of a server, and the plan file is as it was
        assert_eq!(
            rewrite.map(|rewrite| rewrite.stale),
            Err(
                "plan is malformed: snapshot of a plan with item anchors requires a rust-analyzer \
                 LSP session"
                    .to_string()
            )
        );
        assert_eq!(
            std::fs::read_to_string(root.path().join("plan.jsonl")).unwrap(),
            before
        );
    }

    #[test]
    fn a_plan_with_an_items_anchor_is_not_snapshotted_without_a_language_server() {
        // Given a plan whose only item anchor is a run of items, and no language server
        let (root, options) = a_workspace_with_a_plan_of(&[AN_ITEMS_OP]);

        // When it is snapshotted
        let rewrite = snapshotted_without_a_server(options, root.path());

        // Then it is refused for want of a server
        assert_eq!(
            rewrite.map(|rewrite| rewrite.stale),
            Err(
                "plan is malformed: snapshot of a plan with item anchors requires a rust-analyzer \
                 LSP session"
                    .to_string()
            )
        );
    }
}
