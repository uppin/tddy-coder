//! Rehearsing one operation against the language server, and reporting what it would cost.
//!
//! What `check --deep` does beyond reading text: resolve the operation to learn the refusal an
//! apply would give, and survey a cross-crate move to learn its blast radius. Writes nothing.

use crate::crate_move::{self, Survey};
use crate::plan::RefactorKind;
use crate::registry::{BackendRegistry, LanguageBackend, Workspace};
use crate::spawn_record::SpawnRecorder;
use crate::{Overlay, PositionLedger, Result, VisibilityChange};
use std::path::Path;

pub(super) struct Rehearsal {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitProgram,
    ledger: PositionLedger,
    overlay: Overlay,
}

/// What rehearsing one operation against the language server found.
pub(super) struct Rehearsed {
    /// The blast radius, for the one operation that has one to report before it is performed.
    pub(super) survey: Option<Survey>,
    /// The refusal an apply would give, where it would give one.
    pub(super) refusal: Option<String>,
    /// What the operation had to say beyond its edit, in the order it said it: for
    /// `repoint_facade_imports`, one line per path it would rewrite.
    pub(super) notes: Vec<String>,
    /// Every visibility the operation would widen, which `apply` reports and a deep check must too.
    pub(super) widenings: Vec<VisibilityChange>,
}

impl Rehearsal {
    pub(super) fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        git: tddy_git_exec_contract::GitProgram,
    ) -> Self {
        Self {
            fs,
            git,
            ledger: PositionLedger::default(),
            overlay: Overlay::default(),
        }
    }

    pub(super) fn rehearse(
        &mut self,
        root: &Path,
        registry: &mut BackendRegistry,
        index: usize,
        op: &crate::plan::RefactorOp,
        spawns: &SpawnRecorder,
    ) -> Result<Rehearsed> {
        let at = self.ledger.translate_op(op)?;

        // Surveyed before it is resolved, because the two answer different questions: a refusal says
        // the move cannot happen, and the survey says what it would cost if it can. A plan author
        // who gets only the first has to run an apply to learn the second.
        let survey = match self.survey(root, registry, &at) {
            Ok(survey) => survey,
            Err(refusal) => {
                return Ok(Rehearsed {
                    survey: None,
                    refusal: Some(refusal.to_string()),
                    notes: Vec::new(),
                    widenings: Vec::new(),
                })
            }
        };

        let backend = registry.backend_for(Path::new(at.anchor.file()), at.op)?;
        match self.resolve_and_preflight(backend, root, index, &at, spawns) {
            Ok(resolved) => {
                self.ledger.record(&resolved.edit);
                self.overlay.record(&*self.fs, root, &resolved.edit)?;
                Ok(Rehearsed {
                    survey,
                    refusal: None,
                    notes: resolved.notes,
                    widenings: resolved.report,
                })
            }
            Err(refusal) => Ok(Rehearsed {
                survey,
                refusal: Some(refusal.to_string()),
                notes: Vec::new(),
                widenings: Vec::new(),
            }),
        }
    }

    /// Resolve `at`, operation `index`, on `backend` over the rehearsal's overlay — refusing an
    /// untracked move the way `apply` does before it writes ([`super::preflight_moves`]).
    ///
    /// The id is the operation's own: a deep check reads no journal, so there is no earlier epoch's
    /// id-less record for it to continue, which is what the apply loops' `legacy` filter is for.
    fn resolve_and_preflight(
        &self,
        backend: &mut dyn LanguageBackend,
        root: &Path,
        index: usize,
        at: &crate::plan::RefactorOp,
        spawns: &SpawnRecorder,
    ) -> Result<crate::Resolution> {
        let workspace = Workspace {
            root,
            overlay: &self.overlay,
            fs: &*self.fs,
        };
        let resolved = backend.resolve(at, &workspace)?;
        super::preflight_moves(
            index,
            at.id.as_ref(),
            &resolved,
            &self.git,
            root,
            &self.overlay,
            spawns,
        )?;
        Ok(resolved)
    }

    /// The blast radius of a cross-crate move, asked of the backend's own reference engine.
    ///
    /// Only `move_module_to_crate` has one worth reporting separately: every other operation's edits
    /// are whatever its assist returns, so a survey of one would be a second name for the resolution
    /// the rehearsal is about to take anyway. This costs the move a second `textDocument/references`
    /// pass on top of the one its resolution makes — which is the price of reporting the radius and
    /// the refusals in a run that writes nothing either way.
    ///
    /// `move_cluster_to_crate` is deliberately **not** surveyed. A [`Survey`] describes one module —
    /// one `source`, one caller list — so a cluster has one per member, and reporting the first
    /// member's alone would name a fraction of the blast radius as the whole of it. The rehearsal
    /// still resolves the operation, so a cluster's refusals are reported exactly as a single
    /// move's are; what `check --deep` withholds is the survey line, not a verdict.
    ///
    /// `move_test_binary_to_crate` is not surveyed for a different reason: its blast radius is
    /// empty by construction. Cargo builds each `tests/*.rs` as its own crate root, so no `use`
    /// path anywhere in the workspace can name one, and a survey of it would report zero items
    /// reached and zero callers — a line that says only that the operation is the one it is. Its
    /// refusals reach the report the same way a cluster's do, through the resolution.
    fn survey(
        &self,
        root: &Path,
        registry: &mut BackendRegistry,
        op: &crate::plan::RefactorOp,
    ) -> Result<Option<Survey>> {
        if op.op != RefactorKind::MoveModuleToCrate {
            return Ok(None);
        }

        let workspace = Workspace {
            root,
            overlay: &self.overlay,
            fs: &*self.fs,
        };
        let backend = registry.backend_for(Path::new(op.anchor.file()), op.op)?;
        let Some(engine) = backend.module_references() else {
            return Ok(None);
        };

        crate_move::survey(engine, &workspace, op).map(Some)
    }
}

/// A finding for each operation of `ops` that moves a file git does not track, read from the anchor
/// files of the moves whose anchors name the files they move — a static check's half of the refusal
/// `apply` gives before it writes ([`super::preflight_moves`]).
///
/// A cross-crate module move anchors the module's own file, a cluster names one file per member,
/// and a test-binary move anchors the binary. A file not on disk is not judged here: an earlier
/// operation of the plan may be what puts it there, and a missing file is refused for that reason
/// elsewhere.
///
/// # Errors
///
/// Refuses when git cannot be asked.
pub(super) fn untracked_move_anchors(
    root: &Path,
    ops: &[crate::plan::RefactorOp],
    git: &tddy_git_exec_contract::GitProgram,
    spawns: &SpawnRecorder,
) -> Result<Vec<(usize, String)>> {
    let mut findings = Vec::new();
    for (index, op) in ops.iter().enumerate() {
        if !(op.op.moves_across_crates() || op.op == RefactorKind::MoveTestBinaryToCrate) {
            continue;
        }
        let on_disk: Vec<&str> = op
            .anchors()
            .map(|anchor| anchor.file())
            .filter(|file| root.join(file).is_file())
            .collect();
        let paths = crate::apply::untracked_paths(git, root, &on_disk, spawns)?;
        if !paths.is_empty() {
            let refusal = crate::RestructureError::UntrackedMoveSource { op: index, paths };
            findings.push((index, refusal.to_string()));
        }
    }
    Ok(findings)
}

/// A surveyed cross-crate move, as `check --deep` reports it: where the module is going, what
/// reaches it, and the path every caller would need.
///
/// Indented and prefixed rather than numbered like a finding, because a survey is not one — a move
/// with ninety callers is expensive, not defective, and a check that returned non-zero for it would
/// make the report unusable for deciding whether to write the plan that way.
pub(super) fn survey_lines(index: usize, survey: &Survey) -> Vec<String> {
    let mut lines = vec![format!(
        "   op {index} survey: {} -> {} ({}), {} item(s) reached from outside, {} caller(s)",
        survey.source,
        survey.destination.package,
        survey.destination.extern_name,
        survey.reached_from_outside.len(),
        survey.callers.len()
    )];

    if !survey.reached_from_outside.is_empty() {
        lines.push(format!(
            "      reached from outside: {}",
            survey.reached_from_outside.join(", ")
        ));
    }

    lines.extend(
        survey
            .callers
            .iter()
            .map(|caller| format!("      {}: {} -> {}", caller.path, caller.from, caller.to)),
    );
    if let Some(glob) = &survey.reexported_by {
        lines.push(format!(
            "      reached through a glob re-export, not by path: {glob}"
        ));
    }
    lines
}

/// What a deep check prints for one rehearsed operation, in order: the survey's lines, one
/// `visibility:` line per widening in the form `apply` prints it, then one `note:` line per note.
pub(super) fn rehearsed_lines(index: usize, rehearsed: &Rehearsed) -> Vec<String> {
    let mut lines = rehearsed
        .survey
        .as_ref()
        .map(|survey| survey_lines(index, survey))
        .unwrap_or_default();
    lines.extend(
        rehearsed
            .widenings
            .iter()
            .map(|change| crate::console::visibility(&crate::console::widening(change))),
    );
    lines.extend(
        rehearsed
            .notes
            .iter()
            .map(|note| crate::console::note(note)),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crate_move::{CallerRewrite, Destination, DestinationKind};

    fn a_survey_of_the_host_registry(
        reached_from_outside: &[&str],
        callers: Vec<CallerRewrite>,
    ) -> Survey {
        Survey {
            source: "packages/tddy-daemon/src/host_registry.rs".to_string(),
            destination: Destination {
                dir: "packages/tddy-daemon-kernel".to_string(),
                package: "tddy-daemon-kernel".to_string(),
                extern_name: "tddy_daemon_kernel".to_string(),
                kind: DestinationKind::Crate,
            },
            reached_from_outside: reached_from_outside.iter().map(|s| s.to_string()).collect(),
            callers,
            declarations: Vec::new(),
            reexported_by: None,
        }
    }

    /// `check --deep` exists to answer "what would this cost" before an apply pays for it, and for a
    /// cross-crate move the reference set *is* the cost.
    #[test]
    fn reports_the_blast_radius_of_a_cross_crate_move() {
        // Given a surveyed move of one item, reached from one caller
        let survey = a_survey_of_the_host_registry(
            &["HostRegistry"],
            vec![CallerRewrite {
                path: "packages/tddy-daemon/src/runtime.rs".to_string(),
                from: "crate::host_registry::HostRegistry".to_string(),
                to: "tddy_daemon_kernel::host_registry::HostRegistry".to_string(),
            }],
        );

        // When the eighth operation of a plan is surveyed
        let lines = survey_lines(7, &survey);

        // Then the destination, the reached items and each caller's new path are all reported
        assert_eq!(
            lines,
            [
                "   op 7 survey: packages/tddy-daemon/src/host_registry.rs -> tddy-daemon-kernel \
                 (tddy_daemon_kernel), 1 item(s) reached from outside, 1 caller(s)",
                "      reached from outside: HostRegistry",
                "      packages/tddy-daemon/src/runtime.rs: crate::host_registry::HostRegistry -> \
                 tddy_daemon_kernel::host_registry::HostRegistry",
            ]
        );
    }

    /// A module nothing outside reaches is the move a reviewer can wave through, and the report says
    /// so in the same shape rather than by staying quiet.
    #[test]
    fn reports_a_cross_crate_move_no_caller_reaches() {
        // Given a surveyed move nothing outside the module names
        let survey = a_survey_of_the_host_registry(&[], Vec::new());

        // When
        let lines = survey_lines(0, &survey);

        // Then the header stands alone, with nothing claimed about callers
        assert_eq!(
            lines,
            [
                "   op 0 survey: packages/tddy-daemon/src/host_registry.rs -> tddy-daemon-kernel \
              (tddy_daemon_kernel), 0 item(s) reached from outside, 0 caller(s)"
            ]
        );
    }

    /// A module whose items are reached and which has no caller to re-point is reached through its
    /// parent's glob; the survey names that glob rather than leaving "0 caller(s)" unexplained.
    #[test]
    fn names_the_parent_glob_that_reaches_a_module_with_no_callers() {
        // Given a surveyed move whose items are reached only through the parent's glob
        let survey = Survey {
            reexported_by: Some(
                "packages/tddy-session-lifecycle/src/connection_service.rs:4: \
                 pub(crate) use attachment_progress::*;"
                    .to_string(),
            ),
            ..a_survey_of_the_host_registry(&["AttachmentProgressSink"], Vec::new())
        };

        // When
        let lines = survey_lines(0, &survey);

        // Then the glob is named after the reached items
        assert_eq!(
            lines.last().map(String::as_str),
            Some(
                "      reached through a glob re-export, not by path: \
                 packages/tddy-session-lifecycle/src/connection_service.rs:4: \
                 pub(crate) use attachment_progress::*;"
            )
        );
    }

    fn widened(item: &str, from: &str) -> VisibilityChange {
        VisibilityChange {
            item: item.to_string(),
            from: from.to_string(),
            to: "pub(crate)".to_string(),
            reason: None,
        }
    }

    /// `apply` reports every widening an operation performs; a deep check that withheld them could not
    /// show the widening a sibling seam forces, which is the one a plan author most needs to see.
    #[test]
    fn prints_each_widening_between_the_survey_and_the_notes_in_the_form_apply_prints() {
        // Given a rehearsed move with a survey, two widenings and a note
        let rehearsed = Rehearsed {
            survey: Some(a_survey_of_the_host_registry(&[], Vec::new())),
            refusal: None,
            notes: vec!["paths: 1 path(s) re-rooted for the new module".to_string()],
            widenings: vec![
                widened("strip_resize", "private"),
                widened("WrittenPath", "private"),
            ],
        };

        // When its lines are rendered for the third operation
        let lines = rehearsed_lines(2, &rehearsed);

        // Then the survey comes first, each widening as `apply` states it, then the note
        assert_eq!(
            lines,
            [
                "   op 2 survey: packages/tddy-daemon/src/host_registry.rs -> tddy-daemon-kernel \
                 (tddy_daemon_kernel), 0 item(s) reached from outside, 0 caller(s)",
                "   visibility: `strip_resize` private -> pub(crate)",
                "   visibility: `WrittenPath` private -> pub(crate)",
                "   note: paths: 1 path(s) re-rooted for the new module",
            ]
        );
    }
}
