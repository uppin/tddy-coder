//! What a single-shot run tells the operator, and where it tells them.
//!
//! **Through `log`, never through a print macro.** fd 1 belongs to RPC framing whenever this
//! process serves `--stdio`, and a binary that reaches for `println!` in one mode has already lost
//! the discipline in the other — `tddy_code_restructuring::runner` was made silent for exactly
//! this reason, so reintroducing the problem one layer up would undo it. The logger's default
//! destination is stderr (`tddy_log::default_log_config`), which is where these lines land.
//!
//! The shapes are [`tddy_code_restructuring::console`]'s, and they are **called rather than
//! re-stated**: the same operation rendered by two front ends should read the same to the operator
//! who runs both. What is this module's own is the destination and the level — an answer at INFO,
//! a refusal at ERROR — plus the mapping from the wire messages onto the library types the
//! renderer speaks.

use tddy_code_restructuring::console;
use tddy_code_restructuring::runner::{PlanProgress, RunSummary};
use tddy_code_restructuring::verify::{Comparison, Excused};
use tddy_index_daemon_interface::proto::code_index::{
    analyze_event, restructure_event, AnalyzeEvent, AnchorsResponse, ComplexityResponse,
    DuplicateTestsFound, OperationApplied, PlanStatusResponse, PlansResponse, ReportResponse,
    RestructureEvent, RunOutcome, VerifyResponse,
};

/// One event a running operation reported.
///
/// `rehearsal` is the run's own `--dry-run`, carried in because the event vocabulary does not hold
/// it: a summary that said "applied" for a run which wrote nothing would be the one line of this
/// account an operator could act wrongly on.
pub(crate) fn restructure(event: &RestructureEvent, rehearsal: bool) {
    match &event.event {
        Some(restructure_event::Event::Indexing(progress)) => {
            // No per-line stamp: these are log lines, and the log already timestamps them.
            log::info!(target: crate::MAIN, "{}", console::narration("indexing", None, &progress.line));
        }
        Some(restructure_event::Event::Operation(operation)) => applied(operation),
        Some(restructure_event::Event::Note(note)) => {
            log::info!(target: crate::MAIN, "{note}");
        }
        Some(restructure_event::Event::Outcome(outcome)) => ran(outcome, rehearsal),
        Some(restructure_event::Event::Finding(finding)) => {
            log::info!(
                target: crate::MAIN,
                "{}",
                console::finding(&tddy_code_restructuring::runner::Finding {
                    operation: finding.operation as usize,
                    detail: finding.detail.clone(),
                })
            );
        }
        // The service sets exactly one field on every event it sends, so an empty one means this
        // process and the one that produced it disagree about the schema.
        None => log::warn!(target: crate::MAIN, "an event carrying no field at all"),
    }
}

/// What one operation of a plan amounted to, and what it had to widen to get there.
///
/// The widenings come first, as they do in both other front ends: they are what the operation had
/// to do to reach the line that follows.
fn applied(operation: &OperationApplied) {
    for line in applied_lines(operation) {
        log::info!(target: crate::MAIN, "{line}");
    }
}

/// The lines of [`applied`]: widenings, the operation, and its group when it has one.
fn applied_lines(operation: &OperationApplied) -> Vec<String> {
    let mut lines: Vec<String> = operation
        .visibility
        .iter()
        .map(|w| console::visibility(w))
        .collect();
    lines.push(console::operation(
        operation.index as usize,
        // The event counts this operation as done already; the renderer counts from the one
        // before it, as the apply loop that produces the line does.
        (operation.done as usize).saturating_sub(1),
        operation.total as usize,
        &operation.kind,
        operation.files.len(),
        !operation.rehearsed_only,
    ));
    if !operation.group.is_empty() {
        lines.push(console::group(&operation.group));
    }
    lines
}

/// What the whole run amounted to.
fn ran(outcome: &RunOutcome, rehearsal: bool) {
    for line in console::run_summary(
        &RunSummary {
            applied: outcome.applied as usize,
            total: outcome.total as usize,
            stopped_early: outcome.stopped_early,
        },
        rehearsal,
    ) {
        log::info!(target: crate::MAIN, "{line}");
    }
}

/// How many findings a check made, which is also what makes it a failed run.
pub(crate) fn findings(counted: usize) {
    if counted == 0 {
        log::info!(target: crate::MAIN, "{}", console::NO_FINDINGS);
        return;
    }
    log::error!(target: crate::MAIN, "{}", console::findings_refusal(counted));
}

/// The anchor the daemon found, as the JSON document a plan carries it as.
///
/// JSON rather than prose because this answer is written to be pasted into a plan. The response
/// carries the whole anchor — file, item paths and fingerprints included — so nothing is taken from
/// the request. A response without one came from a daemon that predates item anchors, and is said
/// to be that rather than rendered as a bare range a plan could no longer be trusted to carry.
///
/// Whether there was an anchor to render: a run that printed no anchor must not report success.
pub(crate) fn anchors(response: &AnchorsResponse) -> bool {
    if response.anchor_json.is_empty() {
        log::error!(
            target: crate::MAIN,
            "the anchor came back without its JSON — the answering daemon predates item anchors"
        );
        return false;
    }
    log::info!(target: crate::MAIN, "{}", response.anchor_json);
    true
}

/// How far a plan's journal got.
pub(crate) fn plan_status(response: &PlanStatusResponse) {
    for line in console::plan_progress(&PlanProgress {
        completed: response.completed as usize,
        in_flight: response.in_flight as usize,
        pending: response.pending as usize,
        failed: response.failed as usize,
    }) {
        log::info!(target: crate::MAIN, "{line}");
    }
    let stale: Vec<(&str, &str)> = response
        .stale
        .iter()
        .map(|found| (found.op.as_str(), found.reason.as_str()))
        .collect();
    for line in console::stale_operations(&stale) {
        log::info!(target: crate::MAIN, "{line}");
    }
}

/// The plans a root's store holds.
pub(crate) fn plans(response: &PlansResponse) {
    let held: Vec<console::HeldPlanRow> = response
        .plans
        .iter()
        .map(|plan| {
            let stale = plan
                .stale
                .iter()
                .map(|found| (found.op.as_str(), found.reason.as_str()))
                .collect();
            (plan.plan.as_str(), plan.ops as usize, plan.dirty, stale)
        })
        .collect();
    for line in console::loaded_plans(&held) {
        log::info!(target: crate::MAIN, "{line}");
    }
}

/// What holding the tree against a git ref found, and whether it held.
///
/// `holds` is recomputed from the two lists rather than read off the wire: the field is the
/// service's judgement of its own answer, and a renderer that trusted it while printing the lists
/// could state a verdict its own output contradicts.
pub(crate) fn verify(response: &VerifyResponse) {
    let (lines, refusal) = verify_report(response);
    for line in lines {
        log::info!(target: crate::MAIN, "{line}");
    }
    if let Some(refusal) = refusal {
        log::error!(target: crate::MAIN, "{refusal}");
    }
}

/// [`verify`]'s output: the comparison's lines, then each finding in another language's changed
/// files, and why the verify failed, if it did.
fn verify_report(response: &VerifyResponse) -> (Vec<String>, Option<String>) {
    let comparison = comparison_of(response);
    let mut lines = console::comparison(&comparison);
    lines.extend(response.source_findings.iter().cloned());
    let refusal = console::verify_refusal(&comparison, response.source_findings.len());
    (lines, refusal)
}

/// The comparison `response` carries, as the library states it.
fn comparison_of(response: &VerifyResponse) -> Comparison {
    Comparison {
        before: response.before as usize,
        after: response.after as usize,
        missing: response.missing.clone(),
        added: response.added.clone(),
        excused: Excused {
            repointed: response.repointed as usize,
            visibility: response.visibility_normalised as usize,
            cfg_test_gates: response.cfg_test_gates as usize,
        },
    }
}

/// One event a running analysis reported.
///
/// The counts are what distinguishes a long capture from a hung one, which is the reason the RPC
/// streams at all — so every phase the library reports is rendered rather than summarised.
pub(crate) fn analyze(event: &AnalyzeEvent) {
    match &event.event {
        Some(analyze_event::Event::BuildStarted(_)) => {
            log::info!(
                target: crate::MAIN,
                "building instrumented tests — minutes, with nothing to report until it ends"
            );
        }
        Some(analyze_event::Event::CaptureNotice(notice)) => {
            log::info!(target: crate::MAIN, "note: {}", notice.message);
        }
        Some(analyze_event::Event::BuildFinished(built)) => {
            log::info!(target: crate::MAIN, "{} harness(es) to run", built.harnesses);
        }
        Some(analyze_event::Event::HarnessStarted(harness)) => {
            log::info!(
                target: crate::MAIN,
                "[{}/{}] {}: {} test(s)",
                harness.index,
                harness.total,
                harness.spec,
                harness.tests
            );
        }
        Some(analyze_event::Event::TestCaptured(test)) => {
            log::info!(
                target: crate::MAIN,
                "   [{}/{}] {} {}",
                test.index,
                test.total,
                test.name,
                test.status
            );
        }
        Some(analyze_event::Event::CaptureFinished(captured)) => {
            log::info!(
                target: crate::MAIN,
                "captured {} test(s) over {} file(s)",
                captured.tests,
                captured.files
            );
        }
        Some(analyze_event::Event::DuplicateTests(found)) => duplicates(found),
        // The service sets exactly one field on every event it sends, so an empty one means this
        // process and the one that produced it disagree about the schema.
        None => log::warn!(target: crate::MAIN, "an event carrying no field at all"),
    }
}

/// Everything the duplicate detection found.
fn duplicates(found: &DuplicateTestsFound) {
    for group in &found.identical {
        log::info!(
            target: crate::MAIN,
            "identical ({} keys): {}",
            group.signature_size,
            group.tests.join(", ")
        );
    }
    for relation in &found.subsets {
        log::info!(
            target: crate::MAIN,
            "subset ({:.2}): {} ⊂ {}",
            relation.ratio,
            relation.subset,
            relation.superset
        );
    }
    log::info!(
        target: crate::MAIN,
        "{} identical group(s), {} subset relation(s)",
        found.identical.len(),
        found.subsets.len()
    );
}

/// What a report joined, and where it wrote its leaderboard.
///
/// The join rate leads because it is what says whether the leaderboard describes the tree: well
/// below 1 means the join is missing sources, so the scores are over part of it.
pub(crate) fn report(response: &ReportResponse) {
    log::info!(
        target: crate::MAIN,
        "CRAP join: {:.1}% ({} matched, {} unmatched)",
        response.join_rate * 100.0,
        response.matched,
        response.unmatched
    );
    log::info!(target: crate::MAIN, "{}", response.report_path);
}

/// Every function one file holds, with the complexity its branches earn.
pub(crate) fn complexity(response: &ComplexityResponse) {
    for function in &response.functions {
        log::info!(
            target: crate::MAIN,
            "{}:{} {}",
            function.line,
            function.complexity,
            function.name
        );
    }
    log::info!(
        target: crate::MAIN,
        "{} function(s) scored",
        response.functions.len()
    );
}

/// The operator stopped the run, which the service learns from the stream going away.
pub(crate) fn interrupted() {
    log::error!(
        target: crate::MAIN,
        "interrupted — the work was asked to stop, and stops at the end of the unit it is in"
    );
}

/// A refusal, as the thing that failed the run.
pub(crate) fn refusal(status: &tddy_rpc::Status) {
    log::error!(target: crate::MAIN, "{status}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_in_a_group_names_the_group_after_its_line() {
        // Given an applied operation that belongs to the group `signature`
        let operation = OperationApplied {
            index: 2,
            done: 3,
            total: 5,
            kind: "RenameSymbol".to_string(),
            group: "signature".to_string(),
            ..OperationApplied::default()
        };

        // When it is rendered
        let lines = applied_lines(&operation);

        // Then the operation's line is followed by the group's
        assert_eq!(
            lines.last().map(String::as_str),
            Some("   group: signature")
        );
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn an_ungrouped_operation_renders_no_group_line() {
        // Given an applied operation outside any group
        let operation = OperationApplied::default();

        // When it is rendered
        let lines = applied_lines(&operation);

        // Then only the operation's own line appears
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn an_anchor_answer_without_its_json_is_not_a_rendered_anchor() {
        // Given an answer from a daemon that predates item anchors
        let response = AnchorsResponse::default();

        // When it is rendered
        let rendered = anchors(&response);

        // Then nothing was printed for a plan to carry, and the run must not call that success
        assert!(!rendered);
    }

    #[test]
    fn an_anchor_answer_with_its_json_is_rendered() {
        // Given an answer carrying the anchor a plan would hold
        let response = AnchorsResponse {
            anchor_json: r#"{"kind":"items"}"#.to_string(),
            ..AnchorsResponse::default()
        };

        // When it is rendered
        let rendered = anchors(&response);

        // Then it was
        assert!(rendered);
    }

    #[test]
    fn a_held_comparison_with_a_finding_shows_the_finding_and_fails() {
        // Given a comparison that holds, and one parse error in a TOML file it changed
        let finding = "finding: config/app.toml:1:7: parse error: ERROR node".to_string();
        let response = VerifyResponse {
            before: 3,
            after: 3,
            holds: false,
            source_findings: vec![finding.clone()],
            ..VerifyResponse::default()
        };

        // When it is rendered
        let (lines, refusal) = verify_report(&response);

        // Then the finding follows the comparison's lines, and the verify fails on it
        assert_eq!(lines.last(), Some(&finding));
        assert_eq!(refusal, Some(console::source_findings_refusal(1)));
    }

    #[test]
    fn a_held_comparison_with_no_finding_holds() {
        // Given a comparison that holds and nothing found in other languages' files
        let response = VerifyResponse {
            before: 3,
            after: 3,
            holds: true,
            ..VerifyResponse::default()
        };

        // When it is rendered
        let (_, refusal) = verify_report(&response);

        // Then nothing refuses it
        assert_eq!(refusal, None);
    }
}
