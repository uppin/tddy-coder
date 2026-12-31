//! What a run served by the warm index daemon looks like on this binary's console.
//!
//! **The shapes are [`tddy_code_restructuring::console`]'s, and they are called rather than
//! re-stated**: a developer who exports `TDDY_INDEX_SOCKET` must read the same account of the same
//! operation as one who does not, or the variable changes more than where the work happens.
//!
//! What remains here, and is all that ever should have, is the mapping and the destination. The
//! daemon streams *events* — prost messages shaped for a wire — and this maps each one onto the
//! library type the renderer speaks: `RunOutcome` to a `RunSummary`, `PlanStatusResponse` to a
//! `PlanProgress`, `VerifyResponse` to a `Comparison`. Then it writes
//! the lines where this front end writes them.
//!
//! Two destinations, and they must match `restructure_cli::install_console`'s exactly: the answer
//! — findings, per-operation lines, the summary — goes to **stdout**, and the server's narration of
//! how far it got goes **aside, to stderr**. The rule is not cosmetic. A test pins the whole stdout
//! vector of a `check --budget` run against the literal lines the cold path's own suite pins, so
//! the two front ends cannot drift apart silently. It caught this: when #500's run-level narration
//! was merged in, the cold path started sending it to stderr and this renderer was still putting it
//! on stdout, and the assertion failed with the three extra lines.
//!
//! The elapsed-time stamp is the run's own, measured here against this run's clock and handed to
//! [`tddy_code_restructuring::restructure_cli::step_delta`]: it is how long *this console* has been
//! waiting, which is the question its reader is asking.

use std::time::Instant;

use anyhow::Result;
use tddy_code_restructuring::console;
use tddy_code_restructuring::restructure_cli::step_delta;
use tddy_code_restructuring::runner::{PlanProgress, RunSummary};
use tddy_code_restructuring::verify::{Comparison, Excused};
use tddy_index_daemon_interface::proto::code_index::{
    restructure_event, AnchorsResponse, Finding, IndexProgress, OperationApplied,
    PlanStatusResponse, PlansResponse, RestructureEvent, RunOutcome, SnapshotResponse,
    VerifyResponse,
};

/// One line of a run's answer, on the console this front end owns.
fn say(line: &str) {
    println!("{line}");
}

/// One line of the server's narration, beside the answer rather than in it.
fn aside(line: &str) {
    eprintln!("{line}");
}

/// What a run has been told so far, and therefore what it amounts to.
///
/// Findings are counted rather than collected: a check with findings is an *answered* call whose
/// answer is a failed run, so the count is what becomes this process's exit status — the judgement
/// the cold path makes in its own `verdict_on`, made here for the same reason and worded by
/// [`console::findings_refusal`].
///
/// `Anchors` needs no special case here, unlike the cold path — it is a unary RPC, so a client
/// receives a range and no account at all; the waiting the cold path narrates happens inside the
/// daemon and goes to the daemon's log.
pub(crate) struct Rendered {
    /// True when the run was a rehearsal, which decides whether it "resolved" or "applied".
    rehearsal: bool,
    findings: usize,
    /// The terminal event, once it has arrived. `None` is itself an answer — see
    /// [`Self::verdict_on_outcome`].
    outcome: Option<RunOutcome>,
    /// When this run last narrated something, which is what the next line's stamp is measured
    /// against.
    ///
    /// The clock belongs to the run, exactly as the cold path's belongs to its sink: one
    /// `Rendered` per run, so two runs in one process — or two runs served by one daemon — cannot
    /// interleave their deltas through a shared instant. `None` until the first line, which is
    /// therefore stamped `+0ms` rather than with the age of the process.
    narrated: Option<Instant>,
}

impl Rendered {
    pub(crate) fn new(rehearsal: bool) -> Self {
        Self {
            rehearsal,
            findings: 0,
            outcome: None,
            narrated: None,
        }
    }

    /// One event a running operation reported.
    pub(crate) fn event(&mut self, event: &RestructureEvent) -> Result<()> {
        match &event.event {
            Some(restructure_event::Event::Indexing(progress)) => self.indexing(progress),
            Some(restructure_event::Event::Operation(operation)) => self.operation(operation),
            Some(restructure_event::Event::Note(note)) => say(note),
            Some(restructure_event::Event::Outcome(outcome)) => self.outcome(outcome),
            Some(restructure_event::Event::Finding(finding)) => self.finding(finding),
            // The service sets exactly one field on every event it sends, so an empty one means
            // this process and the one that produced it disagree about the schema. Refused rather
            // than skipped: a run whose account has a hole in it is not a run that was reported.
            None => {
                anyhow::bail!(
                    "the index daemon sent an event carrying no field at all: this tddy-tools and \
                     that daemon disagree about code_index.proto"
                )
            }
        }
        Ok(())
    }

    /// One line of the server's narration, stamped with the time since the line before it.
    ///
    /// The stamp is #500's and the reason is #500's: on a six-to-ten-minute crate-graph load it is
    /// the only thing distinguishing a run making progress from one that has hung, so a developer
    /// who exported `TDDY_INDEX_SOCKET` must be given it too. The elapsed time is measured *here*,
    /// against this run's own clock, rather than carried on the event: it is how long this console
    /// has been waiting, which is the question a reader of it is asking.
    pub(crate) fn indexing(&mut self, progress: &IndexProgress) {
        let now = Instant::now();
        let stamp = step_delta(self.narrated, now);
        self.narrated = Some(now);
        aside(&console::narration(
            "indexing",
            Some(&stamp),
            &progress.line,
        ));
    }

    /// What one operation of a plan amounted to, and what it had to widen to get there.
    ///
    /// The widenings come off the event already stated — the daemon's apply loop states each one
    /// with `console::widening` — so all that is left is the account's own prefix.
    fn operation(&self, operation: &OperationApplied) {
        for line in operation_lines(operation) {
            say(&line);
        }
    }

    /// What the whole run amounted to.
    ///
    /// Kept as well as rendered, because it is what [`Self::verdict_on_outcome`] judges: a run
    /// whose account never arrived and one that arrived saying nothing ran are different failures,
    /// and both used to exit zero.
    fn outcome(&mut self, outcome: &RunOutcome) {
        self.outcome = Some(*outcome);
        for line in console::run_summary(&a_run_summary(outcome), self.rehearsal) {
            say(&line);
        }
    }

    fn finding(&mut self, finding: &Finding) {
        self.findings += 1;
        say(&console::finding(&a_finding(finding)));
    }

    /// Whether an apply that ran to the end of its stream is a successful run.
    ///
    /// The counterpart of [`Self::verdict_on_findings`], and the reason an apply no longer ends on
    /// `Ok(())` the moment its stream is drained. Two ways to fail, and neither raised before:
    /// the account never arrived, or it arrived saying no operation ran.
    ///
    /// `applied` under `total` on its own is **not** a failure. A resume and a `--from` both set
    /// out to do the operations left rather than the whole plan, and `RunOutcome` carries no way
    /// to tell those from a truncated run — so the verdict keys on having done nothing at all,
    /// which neither of them produces while there is work left.
    pub(crate) fn verdict_on_outcome(&self) -> Result<()> {
        let Some(outcome) = self.outcome else {
            return Err(anyhow::anyhow!(console::NO_OUTCOME_REFUSAL));
        };
        if outcome.applied == 0 && !outcome.stopped_early {
            return Err(anyhow::anyhow!(console::nothing_applied_refusal(
                outcome.total as usize
            )));
        }
        Ok(())
    }

    /// Whether a check that ran to the end of its stream is a successful run.
    pub(crate) fn verdict_on_findings(&self) -> Result<()> {
        if self.findings == 0 {
            say(console::NO_FINDINGS);
            return Ok(());
        }
        Err(anyhow::anyhow!(console::findings_refusal(self.findings)))
    }
}

/// The plans a daemon's store holds.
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
        say(&line);
    }
}

/// What a snapshot did to `plan`'s header, in the words the in-process run uses.
pub(crate) fn snapshotted(plan: &str, response: &SnapshotResponse) {
    let stale: Vec<(&str, &str)> = response
        .stale
        .iter()
        .map(|found| (found.op.as_str(), found.reason.as_str()))
        .collect();
    for line in console::snapshot_lines(plan, response.paths as usize, response.rewritten, &stale) {
        say(&line);
    }
}

/// That a root's crate graph is loaded in the daemon, so the next request against it is not the one
/// that pays for the load.
pub(crate) fn warmed(workspace_root: &str) {
    say(&format!(
        "{workspace_root} is warm: its crate graph is loaded and queryable"
    ));
}

/// How far a plan's journal got.
pub(crate) fn plan_status(response: &PlanStatusResponse) {
    for line in console::plan_progress(&PlanProgress {
        completed: response.completed as usize,
        in_flight: response.in_flight as usize,
        pending: response.pending as usize,
        failed: response.failed as usize,
    }) {
        say(&line);
    }
    let stale: Vec<(&str, &str)> = response
        .stale
        .iter()
        .map(|found| (found.op.as_str(), found.reason.as_str()))
        .collect();
    for line in console::stale_operations(&stale) {
        say(&line);
    }
}

/// What holding the tree against a git ref found, and whether it held.
pub(crate) fn verify(response: &VerifyResponse) -> Result<()> {
    let (lines, refusal) = verify_report(response);
    for line in &lines {
        say(line);
    }
    refusal.map_or(Ok(()), |refusal| Err(anyhow::anyhow!(refusal)))
}

/// [`verify`]'s output: the comparison's lines, then each finding in another language's changed
/// files, and why the verify failed, if it did.
fn verify_report(response: &VerifyResponse) -> (Vec<String>, Option<String>) {
    let comparison = a_comparison(response);
    let mut lines = console::comparison(&comparison);
    lines.extend(response.source_findings.iter().cloned());
    let refusal = console::verify_refusal(&comparison, response.source_findings.len());
    (lines, refusal)
}

/// The anchor the daemon found, as the JSON document a plan carries it as.
///
/// The response carries the whole anchor — file, item paths and fingerprints included. One without
/// it came from a daemon that predates item anchors, and is refused as that rather than rendered as
/// a bare range a plan could no longer be trusted to carry.
pub(crate) fn anchors(response: &AnchorsResponse) -> Result<()> {
    if response.anchor_json.is_empty() {
        anyhow::bail!(
            "the index daemon answered the anchor without its JSON — it predates item anchors; \
             restart it from this build"
        );
    }
    say(&response.anchor_json);
    Ok(())
}

/// The run summary the renderer speaks, out of the event the daemon sent.
fn a_run_summary(outcome: &RunOutcome) -> RunSummary {
    RunSummary {
        applied: outcome.applied as usize,
        total: outcome.total as usize,
        stopped_early: outcome.stopped_early,
    }
}

/// The finding the renderer speaks, out of the event the daemon sent.
fn a_finding(finding: &Finding) -> tddy_code_restructuring::runner::Finding {
    tddy_code_restructuring::runner::Finding {
        operation: finding.operation as usize,
        detail: finding.detail.clone(),
    }
}

/// The comparison the renderer speaks, out of the answer the daemon sent.
///
/// `holds` is recomputed from the two lists rather than read off the wire: the field is the
/// service's own judgement of its own answer, and a renderer that trusted it while printing the
/// lists could state a verdict its own output contradicts.
fn a_comparison(response: &VerifyResponse) -> Comparison {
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

/// The lines of [`Rendered::operation`]: widenings, the operation, and its group when it has one.
fn operation_lines(operation: &OperationApplied) -> Vec<String> {
    let mut lines: Vec<String> = operation
        .visibility
        .iter()
        .map(|widened| console::visibility(widened))
        .collect();
    lines.push(console::operation(
        operation.index as usize,
        // The event carries how many operations are *done*, which is already this one
        // included; the renderer counts from the one before it, as the cold path's loop does.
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
        let lines = operation_lines(&operation);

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
        let lines = operation_lines(&operation);

        // Then only the operation's own line appears
        assert_eq!(lines.len(), 1);
    }

    /// The daemon counts what a restructure's expected churn set aside, and the console states it
    /// the way the in-process `verify` does — a front end that dropped it would say less than the
    /// others about the same comparison.
    #[test]
    fn a_comparison_carries_what_the_daemon_set_aside_as_expected_churn() {
        // Given a daemon answer that excused a re-pointed call, a widening and a gate line
        let response = VerifyResponse {
            holds: true,
            before: 10,
            after: 11,
            repointed: 1,
            visibility_normalised: 2,
            cfg_test_gates: 1,
            ..VerifyResponse::default()
        };

        // When it becomes the comparison the renderer speaks
        let comparison = a_comparison(&response);

        // Then the counts survive, and the rendered lines carry the summary
        assert_eq!(
            comparison.excused,
            Excused {
                repointed: 1,
                visibility: 2,
                cfg_test_gates: 1
            }
        );
        assert!(
            console::comparison(&comparison)
                .iter()
                .any(|line| line.starts_with("verify: 1 statement(s) re-pointed")),
            "the summary line is missing"
        );
    }

    /// A check with findings is an answered call whose answer is a failed run, which is what
    /// becomes the exit status — the same judgement the cold path makes.
    #[test]
    fn a_check_that_found_something_is_a_failed_run_naming_how_much_it_found() {
        // Given a rendered check that was told about two findings
        let mut rendered = Rendered::new(false);
        rendered
            .event(&finding_event(0, "the anchor names no such symbol"))
            .expect("the event renders");
        rendered
            .event(&finding_event(1, "the move would introduce a cycle"))
            .expect("the event renders");

        // When its verdict is read
        let verdict = rendered.verdict_on_findings();

        // Then the run failed, and the refusal says how many findings there were
        assert_eq!(
            verdict.expect_err("findings fail the run").to_string(),
            "2 finding(s) — see above. Nothing was written."
        );
    }

    #[test]
    fn a_check_that_found_nothing_is_a_successful_run() {
        // Given a rendered check that was told about no findings
        let rendered = Rendered::new(false);

        // When its verdict is read
        // Then the run succeeded
        assert!(rendered.verdict_on_findings().is_ok());
    }

    /// An event with no field set means this binary and the daemon disagree about the schema, and a
    /// run whose account has a hole in it has not been reported.
    #[test]
    fn refuses_an_event_that_carries_no_field_at_all() {
        // Given an event the daemon sent with nothing in it
        let mut rendered = Rendered::new(false);

        // When it is rendered
        let outcome = rendered.event(&RestructureEvent { event: None });

        // Then the run is refused, naming the disagreement
        assert!(
            outcome
                .expect_err("an empty event is refused")
                .to_string()
                .contains("disagree about code_index.proto"),
            "the refusal did not name the schema disagreement"
        );
    }

    fn outcome_event(applied: u32, total: u32, stopped_early: bool) -> RestructureEvent {
        RestructureEvent {
            event: Some(restructure_event::Event::Outcome(RunOutcome {
                applied,
                total,
                stopped_early,
            })),
        }
    }

    /// An apply used to end on `Ok(())` once its stream was drained, so its exit status came
    /// entirely from the stream erroring. A run that performed no operation at all then reported
    /// success, and a script could not tell it from one that did the work.
    #[test]
    fn an_apply_that_performed_no_operation_is_a_failed_run() {
        // Given a rendered apply told that none of its three operations ran
        let mut rendered = Rendered::new(false);
        rendered
            .event(&outcome_event(0, 3, false))
            .expect("the event renders");

        // When its verdict is read
        let verdict = rendered.verdict_on_outcome();

        // Then the run failed, saying what it was asked for and what it did
        assert_eq!(
            verdict
                .expect_err("an apply that did nothing fails")
                .to_string(),
            "0 of 3 operation(s) were applied, and the run was not asked to stop short"
        );
    }

    /// The terminal event is the run's account of itself. A stream that ends without one has left
    /// the caller with no idea whether the plan ran, which is the same hole `event`'s `None` arm
    /// refuses for a malformed event.
    #[test]
    fn an_apply_whose_stream_ended_without_an_outcome_is_a_failed_run() {
        // Given a rendered apply that was told nothing at all
        let rendered = Rendered::new(false);

        // When its verdict is read
        let verdict = rendered.verdict_on_outcome();

        // Then the run failed, naming the missing account rather than the plan
        assert!(verdict
            .expect_err("a run with no outcome fails")
            .to_string()
            .contains("ended without saying what it did"));
    }

    #[test]
    fn an_apply_that_carried_out_its_plan_is_a_successful_run() {
        // Given a rendered apply that applied every operation
        let mut rendered = Rendered::new(false);
        rendered
            .event(&outcome_event(3, 3, false))
            .expect("the event renders");

        // Then the run succeeded
        assert!(rendered.verdict_on_outcome().is_ok());
    }

    /// `--stop-after` is the run doing what it was told, and a partial run asked for is not a
    /// defective one — the apply loop states exactly that where it sets the flag.
    #[test]
    fn an_apply_stopped_where_it_was_told_to_stop_is_a_successful_run() {
        // Given a rendered apply that stopped at the limit it was given
        let mut rendered = Rendered::new(false);
        rendered
            .event(&outcome_event(1, 3, true))
            .expect("the event renders");

        // Then the run succeeded
        assert!(rendered.verdict_on_outcome().is_ok());
    }

    /// A resume, or a `--from`, sets out to do the operations left rather than the whole plan, so
    /// `applied` under `total` is ordinary there. The verdict keys on having done *nothing*, which
    /// those cannot produce while there is anything left to do.
    #[test]
    fn an_apply_that_finished_the_operations_left_to_it_is_a_successful_run() {
        // Given a rendered apply that carried out two of a five-operation plan's remaining work
        let mut rendered = Rendered::new(false);
        rendered
            .event(&outcome_event(2, 5, false))
            .expect("the event renders");

        // Then the run succeeded
        assert!(rendered.verdict_on_outcome().is_ok());
    }

    fn finding_event(operation: u32, detail: &str) -> RestructureEvent {
        RestructureEvent {
            event: Some(restructure_event::Event::Finding(Finding {
                operation,
                detail: detail.to_string(),
            })),
        }
    }

    #[test]
    fn a_held_comparison_with_a_finding_shows_the_finding_and_fails() {
        // Given a comparison that holds, and one parse error in a TOML file it changed
        let finding = "finding: config/app.toml:1:7: parse error: ERROR node".to_string();
        let response = VerifyResponse {
            before: 3,
            after: 3,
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
            ..VerifyResponse::default()
        };

        // When it is rendered
        let (_, refusal) = verify_report(&response);

        // Then nothing refuses it
        assert_eq!(refusal, None);
    }
}
