//! `restructure` subcommands: apply/check/status/anchors/verify/snapshot JSONL plans.
//!
//! **The one module in this crate that prints.** The library returns its results and reports its
//! live account into the sinks this module installs, because a front end that speaks a protocol on
//! stdout — the daemon serving these same operations — would have its frames corrupted by a
//! library writing into that stream. So rendering a result, and deciding that a result means a
//! failed run, both happen here.
//!
//! Moved here from `tddy-tools` by `#unbundle` node 5, and the move is the point: the dispatch used
//! to re-serialize its parsed clap arguments back into a `Vec<String>` (`cli_vector`) so that
//! [`crate::runner::parse_options`] could parse them a second time on the other side of the package
//! boundary. With the dispatch in the crate that owns the runner, the parsed arguments are handed
//! to [`crate::runner::dispatch`] as parsed.
//!
//! The command line's own shape lives in [`crate::restructure_args`], which this module re-exports
//! so that a binary needs one path for both.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use tddy_lsp::allowlist::LanguageId;
use tddy_lsp::registry::{LspKey, LspRegistry};
use tddy_lsp::SpawnObserver;
use tddy_task_contract::TasksFactory;
use tokio_util::sync::CancellationToken;

use crate::backends::rust::ProgressSink;
use crate::console;
use crate::language::SupportRegistry;
use crate::restructure_args::options_for;
use crate::runner::{Command, Options, Outcome};
use crate::spawn_record::{ColdRunSpawnRecord, SpawnRecorder};
use crate::verify::SourceVerify;

pub use crate::restructure_args::parse_position_range;
pub use crate::restructure_args::{
    OpRef, RestructureAnchorsArgs, RestructureArgs, RestructureCheckArgs, RestructureCommand,
    RestructureLinesArgs, RestructureLoadArgs, RestructurePlanArgs, RestructureSnapshotArgs,
    RestructureUnloadArgs, RestructureVerifyArgs,
};

pub async fn run(
    args: RestructureArgs,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tasks: Arc<dyn TasksFactory>,
    git: tddy_git_exec_contract::GitProgram,
) -> Result<()> {
    run_with_installed(args, SupportRegistry::new(), fs, tasks, git).await
}

/// [`run`], routing the files the built-ins do not claim to `installed` — the languages a front end
/// registered after them. `tddy-tools` passes the installed Zed extensions'
/// (`tddy_zed_extensions::InstalledExtensions`), which this crate cannot load itself without
/// depending on the crate that implements its own interface.
///
/// An `anchors`, or a static `check`, whose files a support with no server claims starts no
/// rust-analyzer (`#reshape` extension-outline, R5–R7).
pub async fn run_with_installed(
    args: RestructureArgs,
    installed: SupportRegistry,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tasks: Arc<dyn TasksFactory>,
    git: tddy_git_exec_contract::GitProgram,
) -> Result<()> {
    run_with_extensions(args, installed, Vec::new(), fs, tasks, git).await
}

/// [`run_with_installed`], also handing a `verify`'s changed files of those languages to `verifies`
/// ([`Options::verifies`], `#reshape` extension-code-actions, R5). The cold path starts no server
/// for a verify, so a verify built here judges by what it can without one.
pub async fn run_with_extensions(
    args: RestructureArgs,
    installed: SupportRegistry,
    verifies: Vec<Arc<dyn SourceVerify>>,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tasks: Arc<dyn TasksFactory>,
    git: tddy_git_exec_contract::GitProgram,
) -> Result<()> {
    let mut options = options_for(args, fs, git);
    options.installed = Arc::new(installed);
    options.verifies = verifies;

    // The one place the process directory becomes a workspace root. The library takes the root as a
    // parameter and reads the process directory nowhere, so that one process can serve several
    // trees; a command line is the case where the operator has already chosen a tree by standing in
    // it, and saying so once here is that choice. Read once so the language server and the run it
    // serves cannot disagree about which tree they are working on.
    let root = std::env::current_dir().context("current_dir")?;
    // One sink for both the run's own processes and the language server it starts, so a cold run's
    // record holds `git`, `cargo`, `rustfmt` and rust-analyzer in the one file.
    let record = Arc::new(ColdRunSpawnRecord::for_run_on(&root, options.fs.clone()));
    install_console(&mut options, &record);
    let cancel = cancelled_on_interrupt();
    let rehearsal = options.dry_run;

    // The registry is kept to the run's end: it is what replaces a server during the run.
    let (client, _servers) = if needs_lsp_client(&options) {
        let observer: Arc<dyn SpawnObserver> = Arc::clone(&record) as Arc<dyn SpawnObserver>;
        let (client, servers) = start_servers(&root, &mut options, observer, tasks).await?;
        (Some(client), Some(servers))
    } else {
        (None, None)
    };

    let outcome = tokio::task::spawn_blocking(move || {
        crate::runner::dispatch(&root, options, client, cancel)
    })
    .await
    .context("restructure task join")?
    .map_err(anyhow::Error::msg)?;

    report(outcome, rehearsal)
}

/// Start the run's servers: the shared rust-analyzer client it returns with their registry, and —
/// for an `apply` — one server per installed language a file of the plan belongs to, its client left
/// in [`Options::installed_clients`] so the run's registry routes that language to it (`#reshape`
/// extension-language-server, R6).
async fn start_servers(
    root: &std::path::Path,
    options: &mut Options,
    observer: Arc<dyn SpawnObserver>,
    tasks: Arc<dyn TasksFactory>,
) -> Result<(Arc<tddy_lsp::client::LspClient>, LspRegistry)> {
    let launches = installed_launches_of_an_apply(options);
    let mut allow = SupportRegistry::with_builtins(options.fs.clone()).allow_list();
    // First registration wins, as `SupportRegistry::allow_list` has it: no installed language
    // replaces a built-in's launch.
    for (language, launch) in &launches {
        if !allow.is_allowed(language) {
            allow.allow(language.clone(), launch.clone());
        }
    }
    let lsp_registry = LspRegistry::new(allow, tasks.new_tasks(), Duration::from_secs(600))
        .with_spawn_observer(observer);
    let spawn = |language: LanguageId| {
        lsp_registry.get_or_spawn(LspKey {
            root: root.to_path_buf(),
            language,
        })
    };
    (options.progress)("acquiring shared rust-analyzer client (first run may take minutes)");
    let service = spawn(LanguageId::RUST).await.context("rust-analyzer LSP")?;
    (options.progress)("rust-analyzer client ready");
    service
        .client
        .set_request_timeout(REQUEST_BOUND_ABOVE_ANY_COLD_INDEX);
    for (language, _) in launches {
        let started = spawn(language.clone())
            .await
            .with_context(|| format!("the {language} language server"))?;
        started
            .client
            .set_request_timeout(REQUEST_BOUND_ABOVE_ANY_COLD_INDEX);
        options
            .installed_clients
            .push((language, Arc::clone(&started.client)));
    }
    Ok((Arc::clone(&service.client), lsp_registry))
}

/// The installed languages an `apply`'s plan reaches, each with its launch; none for any other
/// command. A plan that cannot be read or parsed starts no installed server: the run reads the same
/// file next and refuses it in its own words, before any operation would reach a server.
fn installed_launches_of_an_apply(options: &Options) -> Vec<(LanguageId, tddy_lsp::LaunchSpec)> {
    if options.command != Command::Apply {
        return Vec::new();
    }
    options
        .plan()
        .ok()
        .and_then(|plan| options.fs.read_to_string(&plan).ok())
        .and_then(|text| crate::Plan::parse(&text).ok())
        .map(|plan| crate::runner::installed_launches_for(&plan, &options.installed))
        .unwrap_or_default()
}

/// Write a run's result to the console this front end owns, and say whether the run succeeded.
///
/// The wording is [`crate::console`]'s, which is what makes the same operation read the same
/// whether it was served cold by this process or warm by the index daemon. What is *this* front
/// end's, and stays here, is where those lines go — stdout, because this is the only module in the
/// crate that owns a console — and what the result means. A check with findings and a comparison
/// that does not hold are both *answered* calls whose answer is a failed run: the library returns
/// them as values because a caller decides what they mean, and what this caller means by them is a
/// non-zero exit, which `main` produces from the error returned here.
fn report(outcome: Outcome, rehearsal: bool) -> Result<()> {
    for line in console::outcome(&outcome, rehearsal) {
        println!("{line}");
    }
    verdict_on(&outcome)
}

/// Whether a result that was *answered* is nonetheless a failed run.
fn verdict_on(outcome: &Outcome) -> Result<()> {
    match outcome {
        Outcome::Checked(findings) if !findings.is_empty() => {
            Err(anyhow::anyhow!(console::findings_refusal(findings.len())))
        }
        // `applied` under `total` is not the test: a resume and a `--from` both set out to do the
        // operations left rather than the whole plan. Having applied *nothing*, without having
        // been told to stop short, is — and it used to exit zero.
        Outcome::Applied(summary) if summary.applied == 0 && !summary.stopped_early => Err(
            anyhow::anyhow!(console::nothing_applied_refusal(summary.total)),
        ),
        Outcome::Verified(comparison) => refused_verify(comparison, 0),
        Outcome::VerifiedWithFindings(comparison, found) => refused_verify(comparison, found.len()),
        _ => Ok(()),
    }
}

/// [`console::verify_refusal`] as this front end's failed run.
fn refused_verify(comparison: &crate::verify::Comparison, findings: usize) -> Result<()> {
    match console::verify_refusal(comparison, findings) {
        Some(refusal) => Err(anyhow::anyhow!(refusal)),
        None => Ok(()),
    }
}

/// Point a run's live account at the console this front end owns.
///
/// Two destinations, on a rule #500 got right: the server's narration — how far the index got, which
/// assist is outstanding — is **always** stderr, stamped with the time since the line before it, so
/// stdout carries only the answer. `anchors` writes a JSON document there for a caller to paste into
/// a plan, and an indexing line landing in the middle of it would make that document unreadable;
/// the same holds less dramatically for a check's findings and an apply's summary. `anchors`' own
/// per-operation account therefore also goes aside, because its stdout is the document.
fn install_console(options: &mut Options, record: &Arc<ColdRunSpawnRecord>) {
    let account: ProgressSink = if options.command == Command::Anchors {
        Arc::new(report_account_aside)
    } else {
        Arc::new(report_account)
    };
    // Narration goes to stderr for every command, #500's rule and the better one: stdout then
    // carries only the answer — `anchors`' JSON document, a check's findings, an apply's summary —
    // and stays something a caller can read without filtering.
    let progress = a_stamped_sink("indexing", true);
    options.progress = progress;
    options.account = account;
    options.trace = report_trace;
    // The record of every process this run starts, beside the plan's journal. Deferred: it is
    // written only once the run creates `.restructure/`, so a run refused before its baseline
    // `cargo check` passes leaves nothing in the tree — see [`ColdRunSpawnRecord`].
    let observer: Arc<dyn SpawnObserver> = Arc::clone(record) as Arc<dyn SpawnObserver>;
    options.spawns = SpawnRecorder::new(observer);
}

/// A sink that stamps each line with the time since the line before it, and writes it where
/// `aside` says.
///
/// The clock belongs to the sink, not to the process. #500 introduced this stamping over a
/// `static OnceLock<Mutex<Option<Instant>>>`, which is right for a command line — one run, one
/// clock — and wrong for anything serving two callers at once: their deltas would interleave
/// through one shared instant and both accounts would be nonsense. A closure owning its own
/// `Instant` reads identically for the CLI and stays correct when a second caller appears.
fn a_stamped_sink(kind: &'static str, aside: bool) -> ProgressSink {
    let previous: Mutex<Option<Instant>> = Mutex::new(None);
    Arc::new(move |line: &str| {
        let now = Instant::now();
        let stamp = {
            let mut last = previous.lock().expect("the sink's own clock");
            let stamp = step_delta(*last, now);
            *last = Some(now);
            stamp
        };
        let stamped = console::narration(kind, Some(&stamp), line);
        if aside {
            eprintln!("{stamped}");
        } else {
            println!("{stamped}");
        }
    })
}

/// Elapsed time since the previous line, in the units a reader can act on.
///
/// Carried over from #500 unchanged: a phase that took 6 minutes and one that took 60ms want
/// different reactions, and a reader should not have to subtract timestamps to tell them apart.
///
/// **Public because it is the contract between the front ends, not because it is part of a
/// console.** It is pure — instants in, text out, nothing printed — so publishing it leaves this
/// module the only one in the crate that writes to stdout, the invariant
/// `tests/library_returns_its_results.rs` pins. The other front ends are
/// `tddy_tools::index_console`, which narrates the same run served by the index daemon and would
/// otherwise have to restate these units, and `tddy_index_daemon::activity`, which stamps how long
/// a request took in the same vocabulary. A fourth spelling of "+1m30s" is a thing that drifts.
pub fn step_delta(previous: Option<Instant>, now: Instant) -> String {
    let delta = previous
        .map(|earlier| now.duration_since(earlier))
        .unwrap_or(Duration::ZERO);
    let ms = delta.as_millis();
    if ms == 0 {
        "+0ms".to_string()
    } else if ms < 1000 {
        format!("+{ms}ms")
    } else if ms < 60_000 {
        format!("+{:.1}s", delta.as_secs_f64())
    } else {
        format!("+{}m{}s", ms / 60_000, delta.as_secs() % 60)
    }
}

fn report_account(line: &str) {
    println!("{line}");
}

fn report_account_aside(line: &str) {
    eprintln!("{line}");
}

/// Where a seam's diagnostic trace goes when `RESTRUCTURE_TRACE` asks for one.
///
/// Stderr for every command, `anchors` included: a trace is for whoever is working out why a seam
/// behaved as it did, and it must not land in the prose — or the JSON — that stdout is carrying.
fn report_trace(line: &str) {
    eprintln!("   trace: {line}");
}

/// A token this run owns, cancelled when it is asked to stop: `^C`, or `SIGTERM`.
///
/// The library waits for a loading index for as long as its caller is waiting, so for a one-shot
/// command the operator *is* the caller and `^C` is how they say they have stopped. Cancelling
/// rather than dying on the signal is what lets the run unwind through its own refusal — naming
/// where the index got to, with the journal it has written so far left consistent.
///
/// Taking the signal does replace its default disposition for the rest of the process, so `^C` no
/// longer kills the run outright — which is why the token has to reach everywhere a run waits,
/// including a request already in flight. It does:
/// [`crate::backends::LspClientBridge`] drives each request with this token and abandons it, at the
/// server as well as here, and the compile gate kills its build. An apply that is stopped puts back
/// every file it wrote ([`crate::runner::RunUndo`]), which is why `SIGTERM` is taken too: left to its
/// default it would end the process with part of a plan in the tree.
fn cancelled_on_interrupt() -> CancellationToken {
    let cancel = CancellationToken::new();
    let interrupted = cancel.clone();
    tokio::spawn(async move {
        tokio::select! {
            Ok(()) = tokio::signal::ctrl_c() => {}
            () = terminated() => {}
        }
        interrupted.cancel();
    });
    cancel
}

/// Resolves when this process is sent `SIGTERM`; never, where it cannot be listened for.
async fn terminated() {
    #[cfg(unix)]
    if let Ok(mut signals) =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
    {
        signals.recv().await;
        return;
    }
    std::future::pending::<()>().await;
}

/// How long one LSP request may go unanswered before the transport gives up on it.
///
/// **Not a way out of a wedged request.** That was the old justification, and it no longer holds:
/// [`crate::backends::LspClientBridge`] drives every request with this run's cancellation token,
/// so a `^C` reaches one in flight and the bound is not what an interrupted operator waits on.
///
/// What is left is the reason it must stay *high*. `RustBackend::request_settled` maps an expired
/// bound to "the server is still catching up" and re-issues the request, a bounded number of
/// times — so the bound multiplied by that count is a hard ceiling on how long a cold index may
/// take, whatever the caller is willing to wait. At the client's interactive default (10s) that
/// ceiling is minutes, which is a budget by the back door and the very defect the budgets were
/// removed to fix. Ten minutes puts it clear of any single request against a cold graph, leaving
/// the end of a run where this library wants it: with the caller.
const REQUEST_BOUND_ABOVE_ANY_COLD_INDEX: Duration = Duration::from_secs(600);

fn needs_lsp_client(options: &Options) -> bool {
    match options.command {
        Command::Apply => true,
        // An `anchors` over a file only an installed language without a server claims is answered
        // from the file's text.
        Command::Anchors => !options
            .source()
            .is_ok_and(|source| options.is_served_without_a_server(&source)),
        Command::Check => options.deep,
        // A snapshot re-hashes the files the plan's header names against the working tree. There
        // is no seam to resolve and nothing to ask a server about, so starting one would cost
        // minutes of indexing to produce an answer `sha256` already has — unless the plan has item
        // anchors, which only a server can re-resolve.
        Command::Snapshot => options.plan_item_anchors_need_a_server(),
        // The store's commands are answered by the index daemon; without one they are refused
        // before any server would be needed.
        Command::Status | Command::Verify | Command::Load | Command::Unload | Command::Plans => {
            false
        }
        // The graph a warm loads is the daemon's to hold; this process has none to load it into.
        Command::Warm => false,
        // A count of lines in files on disk: nothing to resolve.
        Command::Lines => false,
    }
}

#[cfg(test)]
mod tests {
    // Carried over from #500 with the function, which moved here when the library stopped printing.
    // Four cases because each picks a different unit, and a reader acts on the unit: `+250ms` and
    // `+1m30s` want opposite reactions and a single format would bury one of them.
    #[test]
    fn stamps_elapsed_time_since_the_previous_line() {
        let t0 = Instant::now();
        assert_eq!(step_delta(None, t0), "+0ms");
        assert_eq!(
            step_delta(Some(t0), t0 + Duration::from_millis(250)),
            "+250ms"
        );
        assert_eq!(step_delta(Some(t0), t0 + Duration::from_secs(3)), "+3.0s");
        assert_eq!(step_delta(Some(t0), t0 + Duration::from_secs(90)), "+1m30s");
    }

    #[test]
    fn a_stamped_sink_keeps_its_own_clock_rather_than_sharing_one() {
        // Given two sinks, as two concurrent callers would each own
        let first = a_stamped_sink("indexing", true);
        let second = a_stamped_sink("indexing", true);

        // When both are written to, interleaved
        first("one");
        second("two");
        first("three");

        // Then neither panicked on a poisoned shared clock, and each advanced its own. The
        // process-global `static` this replaced would have had both callers' deltas measured
        // against whichever line was written last, by either of them.
        second("four");
    }

    use super::*;
    use clap::Parser;

    fn parse(argv: &[&str]) -> Options {
        let mut all = vec!["restructure"];
        all.extend_from_slice(argv);
        options_for(
            RestructureArgs::parse_from(all),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
    }

    #[test]
    fn the_language_server_is_started_only_for_the_commands_that_resolve_through_it() {
        // Given one run of each shape
        // When each is asked whether it needs rust-analyzer
        // Then apply and anchors do, check only when deep, and status and verify never
        assert!(needs_lsp_client(&parse(&["apply", "plan.jsonl"])));
        assert!(needs_lsp_client(&parse(&[
            "anchors",
            "src/lib.rs",
            "--items",
            "One"
        ])));
        assert!(needs_lsp_client(&parse(&["check", "plan.jsonl", "--deep"])));
        assert!(!needs_lsp_client(&parse(&["check", "plan.jsonl"])));
        assert!(!needs_lsp_client(&parse(&["status", "plan.jsonl"])));
        assert!(!needs_lsp_client(&parse(&["verify", "--against", "HEAD"])));
        assert!(!needs_lsp_client(&parse(&["warm"])));
    }

    /// The cold path's half of the same judgement the warm one makes in `verdict_on_outcome`.
    /// Both front ends have to agree, or `TDDY_INDEX_SOCKET` changes whether a run that did
    /// nothing is reported as a success.
    #[test]
    fn an_apply_that_performed_no_operation_is_a_failed_run() {
        // Given a run that applied none of its three operations, unasked
        let outcome = Outcome::Applied(crate::runner::RunSummary {
            applied: 0,
            total: 3,
            stopped_early: false,
        });

        // Then the run failed, saying what it was asked for and what it did
        assert_eq!(
            verdict_on(&outcome)
                .expect_err("an apply that did nothing fails")
                .to_string(),
            "0 of 3 operation(s) were applied, and the run was not asked to stop short"
        );
    }

    /// `--stop-after` is the run doing what it was told, which the apply loop says in as many
    /// words where it sets the flag. A partial run that was asked for is not a defective one.
    #[test]
    fn an_apply_stopped_where_it_was_told_to_stop_is_a_successful_run() {
        // Given a run that stopped at the limit it was given
        let outcome = Outcome::Applied(crate::runner::RunSummary {
            applied: 1,
            total: 3,
            stopped_early: true,
        });

        // Then the run succeeded
        assert!(verdict_on(&outcome).is_ok());
    }

    /// A resume and a `--from` set out to do the operations left, not the whole plan, so `applied`
    /// under `total` is ordinary. Keying the verdict on that instead would fail every resume.
    #[test]
    fn an_apply_that_finished_the_operations_left_to_it_is_a_successful_run() {
        // Given a resumed run that carried out the two operations remaining in a five-op plan
        let outcome = Outcome::Applied(crate::runner::RunSummary {
            applied: 2,
            total: 5,
            stopped_early: false,
        });

        // Then the run succeeded
        assert!(verdict_on(&outcome).is_ok());
    }

    /// The whole point of the subcommand is that it is cheap. A snapshot reads bytes and hashes
    /// them; starting rust-analyzer for it would cost the six-to-ten-minute crate-graph load this
    /// command exists to let an author avoid paying twice.
    #[test]
    fn a_snapshot_needs_no_language_server() {
        // Given a snapshot of a plan
        // When it is asked whether it needs rust-analyzer
        // Then it does not — it reads the tree and hashes it
        assert!(!needs_lsp_client(&parse(&["snapshot", "plan.jsonl"])));
    }

    /// Kept as an assertion on the number because it is a policy, not an incidental default.
    ///
    /// The bound is no longer how a run gets out of a wedged request — the run's cancellation
    /// token reaches one in flight now — so what is left to justify is that it stays *well clear*
    /// of a cold index. `request_settled` re-issues a request whose bound expired, up to
    /// `CONTENT_MODIFIED_RETRIES` times, so a bound anywhere near the client's interactive default
    /// (10s) puts a hard ceiling of retries × bound on indexing: a budget by the back door, and
    /// the defect removing the budgets was meant to fix.
    #[test]
    fn keeps_the_per_request_bound_far_above_what_a_cold_index_takes_to_answer_one_request() {
        // Given the per-request bound a run installs on the shared client
        // When it is read
        // Then it is the ten minutes a cold index can take to answer one request, not the seconds
        // an interactive query gets
        assert_eq!(REQUEST_BOUND_ABOVE_ANY_COLD_INDEX, Duration::from_secs(600));
    }
}
