//! What a run was asked for: the flags, the one positional argument, and the usage a refusal
//! prints.
//!
//! Its own module because use the command line is a surface of its own — `restructure_cli` gave up its
//! clap half to `restructure_args` for the same reason — and because every entry point takes
//! [`Options`] without caring how it was read.

use crate::backends::rust::{discard, ProgressSink, RustSupport, WAIT_HEARTBEAT};
use crate::bazel::Bazel;
use crate::language::SupportRegistry;
use crate::spawn_record::SpawnRecorder;
use crate::{RestructureError, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tddy_lsp::client::LspClient;
use tddy_lsp::LanguageId;

use super::installed_servers::InstalledServers;

const USAGE: &str = "\
usage:
  restructure apply  <plan.jsonl> [--dry-run] [--resume] [--from N] [--stop-after N]
  restructure status <plan.jsonl>
  restructure check  <plan.jsonl> [--deep] [--budget LINES]
  restructure anchors <file.rs> --items A,B,C
  restructure verify --against <git-ref> [--retarget OLD=NEW]... [--repoint OLD=NEW]...
  restructure snapshot <plan.jsonl>

  --dry-run     resolve every operation and print the edits without writing anything
  --resume      continue a plan whose journal already exists
  --from N      replay the journal, then begin executing at operation N
  --stop-after N  apply only the first N operations and stop
  --deep        also resolve every operation through the language server, reporting the refusals an
                apply would give, and the blast radius of every cross-crate move. Writes nothing
                either way
  --budget LINES
                report every file the plan names that is longer than LINES. A record of where the
                tree stands, not a gate: the check's verdict is what its findings say either way
  --items A,B,C the items an emitted range anchor must cover, in any order
  --against REF the git ref to compare the working tree's statements against";

/// Which subcommand a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Apply,
    Status,
    Check,
    Anchors,
    Verify,
    Snapshot,
    /// Load plans into the index daemon's store — a daemon-only command.
    Load,
    /// Flush and drop plans from the index daemon's store — a daemon-only command.
    Unload,
    /// List the plans the index daemon holds — a daemon-only command.
    Plans,
    /// Load a root's crate graph into the index daemon — a daemon-only command.
    Warm,
    /// Print the production lines of each named file — answered in process, no server.
    Lines,
}

/// What a restructuring run was asked for, and where its live account goes.
///
/// The three destinations are here rather than in each entry point's parameter list because they
/// belong to the same thing the flags do — what this one run was asked for — and because they are
/// the caller's, not this library's. Every one of them is silent by default: a library that was
/// not asked to report says nothing, and the only module in this crate that prints is its
/// command-line front end.
pub struct Options {
    pub command: Command,
    /// The one positional argument: a plan for `apply`, `status`, `check` and `snapshot`, a
    /// source file for `anchors`, and nothing at all for `verify`.
    pub target: Option<PathBuf>,
    pub dry_run: bool,
    pub resume: bool,
    pub from: Option<usize>,
    /// `--from` as an operation's id rather than its index; at most one of the two is set.
    pub from_id: Option<crate::plan::OpId>,
    pub stop_after: Option<usize>,
    /// Whether `check` resolves each operation through the language server as well as reading text.
    pub deep: bool,
    /// The line count above which `check` reports a file the plan names.
    pub budget: Option<usize>,
    /// The items `anchors` must cover.
    pub items: Vec<String>,
    /// The plans `load` / `unload` name.
    pub plans: Vec<PathBuf>,
    /// `unload --all`.
    pub all: bool,
    /// The files `lines` measures, in the order they were named.
    pub files: Vec<PathBuf>,
    /// The position `anchors --at` names: the innermost item enclosing it is what is anchored.
    pub at: Option<crate::edit::Range>,
    /// The git ref `verify` compares against.
    pub against: Option<String>,
    /// The `OLD=NEW` retargets `verify` is told of (`--retarget`, repeatable).
    pub retargets: Vec<String>,
    /// The `OLD=NEW` call re-points `verify` is told of (`--repoint`, repeatable).
    pub repoints: Vec<String>,
    /// The `self` rebinds `verify` is told of (`--rebind NAME`, repeatable).
    pub rebinds: Vec<String>,
    /// The `TYPE=NAME` detaches `verify` is told of (`--detach`, repeatable).
    pub detaches: Vec<String>,
    /// Where the language server's own indexing lines go while an operation waits for an index.
    ///
    /// Progress happens *while* a call is in flight and has nowhere to wait, so it needs a sink
    /// rather than a return value — the reasoning `backends::rust` gives for its own sink.
    pub progress: ProgressSink,
    /// Where a run's running account goes: one line per operation an apply lands, the blast radius
    /// a deep check surveys, and the file-budget report.
    ///
    /// A second sink rather than lines on the first, because the two are different claims: one is
    /// the server saying how far it has got, and this is the run saying what it has just done. A
    /// front end that merged them could not tell them apart again. Kept live rather than folded
    /// into the returned value because an apply's account is only worth anything as it happens —
    /// a line for an operation means that operation's edit is already on disk and in the journal.
    pub account: ProgressSink,
    /// Where a diagnostic trace goes when `RESTRUCTURE_TRACE` asks for one.
    ///
    /// A bare pointer rather than a [`ProgressSink`] because a trace has one destination per front
    /// end rather than one per caller — the audience is whoever is working out why a seam behaved
    /// as it did, not the person waiting. Silent by default, like the other two.
    pub trace: fn(&str),
    /// Where a record of every process this run starts goes: `git`, `cargo check` or `bazel build`,
    /// `rustfmt`.
    ///
    /// Silent by default, like the three above. A failure to write the record never fails the run.
    pub spawns: SpawnRecorder,
    /// The Bazel a Bazel workspace is checked with: `TDDY_BAZEL`'s, or `bazel` on a clean `PATH`.
    ///
    /// A collaborator, like the sinks above: no flag sets it, and a test names a stand-in.
    pub bazel: Bazel,
    /// The git every command of the run executes: resolved once by the wiring that started the
    /// front end (`TDDY_GIT_BIN` when set, else `git` on `PATH`), like `fs` is.
    pub git: tddy_git_exec_contract::GitProgram,
    /// How often a wait that lasts says what it is waiting for, through [`Self::progress`].
    ///
    /// Not a budget: no wait ends at it, and a run still waits until the server is ready or its
    /// caller stops it. A collaborator rather than a flag — a front end never sets it, and a test
    /// shortens it so that it does not have to wait thirty seconds for a beat. The waits of a run
    /// beat at this cadence; the compile gate's check does too.
    pub wait_heartbeat: Duration,
    /// The languages registered after the built-ins — an installed Zed extension's — that this run
    /// routes the files the built-ins do not claim to.
    ///
    /// A collaborator, like the sinks above: the front end builds it (`tddy-tools` and the index
    /// daemon, through `tddy_zed_extensions::InstalledExtensions`), because this crate cannot
    /// depend on the crate that loads extensions. Empty by default — no language beyond the
    /// built-ins, which is what a run knew before extensions existed. An `anchors` or a static
    /// `check` whose files are all claimed by a support with no server starts no language server
    /// (`#reshape` extension-outline, R5–R7).
    /// The filesystem port this run's file I/O goes through. Disk at the front ends;
    /// a test (or an embedding host) may run a whole restructure against another
    /// implementation. A collaborator like [`Self::installed`].
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub installed: Arc<SupportRegistry>,
    /// The clients of the servers the front end started for languages of [`Self::installed`],
    /// by language — one per language [`super::installed_launches_for`] names for the plan.
    ///
    /// A collaborator like [`Self::installed`]: an apply routes an installed language's operations
    /// to its server only when one is here, and builds its backend without one otherwise
    /// (`#reshape` extension-language-server, R6). Empty by default.
    pub installed_clients: Vec<(LanguageId, Arc<LspClient>)>,
    /// The verifies `verify` hands the changed files of a language beyond Rust to — an installed
    /// extension's, built by the front end for the same reason [`Self::installed`] is (`#reshape`
    /// extension-code-actions, R5). Empty by default: `verify` compares Rust files only, as it
    /// always did.
    pub verifies: Vec<Arc<dyn crate::verify::SourceVerify>>,
}

impl Options {
    /// A run over `fs` with every other setting at its default: an `apply` of no plan yet, with
    /// silent sinks and no installed language.
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>, git: tddy_git_exec_contract::GitProgram) -> Self {
        Options {
            command: Command::Apply,
            target: None,
            dry_run: false,
            resume: false,
            from: None,
            from_id: None,
            stop_after: None,
            deep: false,
            budget: None,
            items: Vec::new(),
            at: None,
            plans: Vec::new(),
            all: false,
            files: Vec::new(),
            against: None,
            retargets: Vec::new(),
            repoints: Vec::new(),
            rebinds: Vec::new(),
            detaches: Vec::new(),
            fs,
            progress: discard(),
            account: discard(),
            trace: untraced,
            spawns: SpawnRecorder::discard(),
            bazel: Bazel::default(),
            git,
            wait_heartbeat: WAIT_HEARTBEAT,
            installed: Arc::new(SupportRegistry::new()),
            installed_clients: Vec::new(),
            verifies: Vec::new(),
        }
    }
}

/// Read a command line into options, taking flags and the positional argument in any order.
pub fn parse_options(
    args: &[String],
    fs: Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitProgram,
) -> Result<Options> {
    let mut options = Options {
        command: command_of(args),
        ..Options::new(fs, git)
    };

    let mut rest = args[1..].iter();
    while let Some(argument) = rest.next() {
        options.absorb(argument, &mut rest)?;
    }
    Ok(options)
}

/// Which subcommand the first argument names.
pub fn command_of(args: &[String]) -> Command {
    match args.first().map(String::as_str) {
        Some("status") => Command::Status,
        Some("check") => Command::Check,
        Some("anchors") => Command::Anchors,
        Some("verify") => Command::Verify,
        Some("snapshot") => Command::Snapshot,
        _ => Command::Apply,
    }
}

impl Options {
    /// Whether this run continues a journal an earlier run left (`--resume`, or `--from`), rather
    /// than starting the plan fresh.
    pub fn continues_a_journal(&self) -> bool {
        self.resume || self.from.is_some() || self.from_id.is_some()
    }

    /// Absorb one argument, taking a value from `rest` for the flags that carry one.
    fn absorb<'a>(
        &mut self,
        argument: &str,
        rest: &mut impl Iterator<Item = &'a String>,
    ) -> Result<()> {
        match argument {
            "--dry-run" => self.dry_run = true,
            "--deep" => self.deep = true,
            "--resume" => self.resume = true,
            "--from" => self.from = Some(numeric_value(rest.next(), "--from")?),
            "--stop-after" => self.stop_after = Some(numeric_value(rest.next(), "--stop-after")?),
            "--budget" => self.budget = Some(numeric_value(rest.next(), "--budget")?),
            "--items" => self.items = comma_separated(rest.next())?,
            "--against" => {
                self.against = Some(
                    rest.next()
                        .ok_or_else(|| usage("--against needs a git ref"))?
                        .clone(),
                )
            }
            "--retarget" => self.retargets.push(
                rest.next()
                    .ok_or_else(|| usage("--retarget needs OLD=NEW"))?
                    .clone(),
            ),
            "--repoint" => self.repoints.push(
                rest.next()
                    .ok_or_else(|| usage("--repoint needs OLD=NEW"))?
                    .clone(),
            ),
            "--rebind" => self.rebinds.push(
                rest.next()
                    .ok_or_else(|| usage("--rebind needs NAME"))?
                    .clone(),
            ),
            "--detach" => self.detaches.push(
                rest.next()
                    .ok_or_else(|| usage("--detach needs TYPE=NAME"))?
                    .clone(),
            ),
            flag if flag.starts_with("--") => return Err(usage(format!("unknown flag `{flag}`"))),
            path if self.target.is_none() => self.target = Some(PathBuf::from(path)),
            extra => {
                return Err(usage(format!(
                    "`{extra}` is a second positional argument; a run takes one"
                )))
            }
        }
        Ok(())
    }

    /// The plan a command was given, named as such in the failure.
    pub fn plan(&self) -> Result<PathBuf> {
        self.target
            .clone()
            .ok_or_else(|| usage("a plan file is required"))
    }

    /// [`Self::installed`] with [`Self::installed_clients`] as their running servers: what an
    /// apply's registry routes installed languages through.
    pub fn installed_servers(&self) -> InstalledServers {
        self.installed_clients.iter().fold(
            InstalledServers::over(Arc::clone(&self.installed)),
            |servers, (language, client)| servers.with_client(language.clone(), Arc::clone(client)),
        )
    }

    /// Whether `file` is claimed by a language of [`Self::installed`] that runs no server, and by
    /// no built-in: its item anchors are answered from the file's text, so nothing about it needs a
    /// language server (`#reshape` extension-outline, R5–R7).
    pub fn is_served_without_a_server(&self, file: &Path) -> bool {
        !RustSupport::claims_source(file)
            && self
                .installed
                .support_of(file)
                .is_some_and(|support| support.launch().is_none())
    }

    /// Whether the plan's item anchors need a language server to resolve: one lies in a file that is
    /// not [served without a server](Self::is_served_without_a_server). A plan that cannot be read or
    /// parsed has none to resolve, and says why when the command that named it reads it.
    pub fn plan_item_anchors_need_a_server(&self) -> bool {
        self.plan()
            .ok()
            .and_then(|path| self.fs.read_to_string(&path).ok())
            .and_then(|text| crate::Plan::parse(&text).ok())
            .is_some_and(|plan| {
                plan.ops.iter().flat_map(|op| op.anchors()).any(|anchor| {
                    matches!(
                        anchor,
                        crate::Anchor::Item { .. } | crate::Anchor::Items { .. }
                    ) && !self.is_served_without_a_server(Path::new(anchor.file()))
                })
            })
    }

    /// The source file a command was given.
    pub fn source(&self) -> Result<PathBuf> {
        self.target
            .clone()
            .ok_or_else(|| usage("a source file is required"))
    }
}

fn comma_separated(value: Option<&String>) -> Result<Vec<String>> {
    Ok(crate::item_anchor::parse_item_list(value.ok_or_else(
        || usage("--items needs a comma-separated list"),
    )?))
}

fn numeric_value<T: std::str::FromStr>(value: Option<&String>, flag: &str) -> Result<T> {
    value
        .and_then(|raw| raw.parse().ok())
        .ok_or_else(|| usage(format!("{flag} needs a whole number")))
}

pub(super) fn usage(reason: impl std::fmt::Display) -> RestructureError {
    RestructureError::MalformedPlan(format!("{reason}\n{USAGE}"))
}

/// The trace nothing is told, for a caller that installed no destination for one.
fn untraced(_line: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(flags: &[&str]) -> Vec<String> {
        let mut all = vec!["apply".to_string(), "plan.jsonl".to_string()];
        all.extend(flags.iter().map(|flag| flag.to_string()));
        all
    }

    /// The flag was withdrawn with the budgets it configured. Accepting and ignoring it would be
    /// worse than refusing it: a run would look bounded and wait for as long as its caller does.
    #[test]
    fn refuses_the_withdrawn_indexing_budget_flag_rather_than_accepting_a_number_nothing_honours() {
        // Given a run that still passes the withdrawn flag
        let outcome = parse_options(
            &args(&["--indexing-budget", "900"]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        );

        // Then it is refused as an unknown flag, naming it. `Options` carries no `Debug`, so the
        // accepted half is discarded before the refusal is read.
        let error = outcome.map(|_| ()).expect_err("a refusal").to_string();
        assert!(error.contains("--indexing-budget"), "{error}");
    }

    /// Withdrawing the flag must not cost the run its remaining flags: `--from` is parsed by the
    /// same loop and takes a value the same way, and a run still has to be resumable.
    #[test]
    fn still_reads_the_numeric_flags_the_run_does_take() {
        // Given a run resumed at an operation, stopping after a count
        let options = parse_options(
            &args(&["--from", "3", "--stop-after", "7"]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then both numbers reach the run
        assert_eq!(options.from, Some(3));
        assert_eq!(options.stop_after, Some(7));
    }

    /// The usage text is what a refused run prints, so a withdrawn flag must not still be
    /// advertised there — the next reader would pass it and be refused.
    #[test]
    fn stops_advertising_the_indexing_budget_in_its_usage() {
        // Given the usage a refusal prints
        // When it is read
        // Then it names no indexing budget
        assert!(!USAGE.contains("--indexing-budget"), "{USAGE}");
    }

    /// The legacy flag parser reads `--items` too, and a generic self type's comma is part of the
    /// item it names, not a separator.
    #[test]
    fn keeps_the_commas_of_a_generic_self_type_inside_an_item() {
        // Given an anchors run naming a generic impl block between two plain items
        let options = parse_options(
            &[
                "anchors".to_string(),
                "src/lib.rs".to_string(),
                "--items".to_string(),
                "One, <Pair<A, B>> ,Two".to_string(),
            ],
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then three items are read, the generic one whole and trimmed
        assert_eq!(options.items, vec!["One", "<Pair<A, B>>", "Two"]);
    }

    #[test]
    fn reads_a_plan_named_after_a_flag() {
        // Given check --deep plan.jsonl
        let options = parse_options(
            &[
                "check".to_string(),
                "--deep".to_string(),
                "plan.jsonl".to_string(),
            ],
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then the plan and deep flag are both read
        assert_eq!(options.target, Some(PathBuf::from("plan.jsonl")));
        assert!(options.deep);
        assert_eq!(options.command, Command::Check);
    }

    #[test]
    fn refuses_a_second_plan_file() {
        // Given two positional plan paths
        let outcome = parse_options(
            &[
                "apply".to_string(),
                "one.jsonl".to_string(),
                "two.jsonl".to_string(),
            ],
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        );

        // Then parsing fails
        assert!(outcome.is_err());
    }

    #[test]
    fn reads_the_flags_that_were_already_there() {
        // Given dry-run, from, and stop-after flags
        let options = parse_options(
            &args(&["--dry-run", "--from", "3", "--stop-after", "2"]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then each flag is parsed
        assert!(options.dry_run);
        assert_eq!(options.from, Some(3));
        assert_eq!(options.stop_after, Some(2));
    }

    #[test]
    fn reads_the_file_budget_a_run_was_given() {
        // Given a file-budget flag
        let options = parse_options(
            &args(&["--budget", "500"]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then the budget is parsed
        assert_eq!(options.budget, Some(500));
    }

    #[test]
    fn leaves_the_file_budget_unset_when_none_was_given() {
        // Given no file-budget flag
        let options = parse_options(
            &args(&[]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        )
        .unwrap();

        // Then no budget is reported on
        assert_eq!(options.budget, None);
    }

    #[test]
    fn refuses_a_file_budget_that_is_not_a_number() {
        // Given a non-numeric budget
        let outcome = parse_options(
            &args(&["--budget", "short"]),
            tddy_fs_testing::disk_fs(),
            tddy_workspace_bins::git_stub::git_program(),
        );

        // Then parsing fails
        assert!(outcome.is_err());
    }
}
