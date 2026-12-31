//! What the command line may say, and which of the two lifetimes it asks for.
//!
//! Nothing here runs anything or writes anywhere: a subcommand becomes the **proto request struct**
//! its RPC carries, so the single-shot path has one thing left to do — `await` the trait method.
//! That is the whole reason this binary has one code path rather than two: the command line is a
//! second way of *constructing a request*, not a second implementation of the operations.
//!
//! Split from `main.rs` because the two answer different questions, the way
//! `tddy_code_restructuring::restructure_args` is split from `restructure_cli`: this module is the
//! shape of the arguments, and that one is the shape of the process.

mod analyze;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use tddy_index_daemon_interface::proto::code_index::{
    AnchorsRequest, ApplyRequest, CheckRequest, ComplexityRequest, CoverageRequest,
    DuplicateTestsRequest, ListPlansRequest, LoadPlansRequest, PlanStatusRequest, ReportRequest,
    SourcePosition, SourceRange, UnloadPlansRequest, VerifyRequest,
};

use crate::cli::analyze::AnalyzeCommand;

#[derive(Parser)]
#[command(
    name = "tddy-index-daemon",
    about = "A warm rust-analyzer index, served over gRPC and stdio — or one operation, run in \
             process, and gone"
)]
pub(crate) struct IndexDaemonArgs {
    #[command(subcommand)]
    pub(crate) operation: Option<Operation>,

    /// Serve gRPC on this socket address, e.g. `127.0.0.1:7777`.
    #[arg(long, value_name = "ADDR")]
    pub(crate) grpc: Option<SocketAddr>,

    /// Serve gRPC on this AF_UNIX socket path, for a caller that reaches this process by
    /// filesystem coordinate rather than by port.
    #[arg(long, value_name = "PATH")]
    pub(crate) grpc_uds: Option<PathBuf>,

    /// Serve over this process's own stdin and stdout, which dedicates fd 1 to RPC framing.
    #[arg(long)]
    pub(crate) stdio: bool,

    /// Ask whether a daemon is serving this AF_UNIX socket, and exit — serving nothing itself.
    ///
    /// A liveness probe that stands on an answer rather than on an inference. A pid proves that
    /// something with that number is alive and a socket file outlives the process that bound it,
    /// so neither says a daemon is reachable; this dials the socket and issues `Workspaces`, the
    /// cheapest call the service has. It reaches no language server and loads no crate graph.
    #[arg(long, value_name = "PATH", conflicts_with_all = ["grpc", "grpc_uds", "stdio"])]
    pub(crate) ping: Option<PathBuf>,

    /// Send this process's stderr — its log, and anything a library writes there directly — to
    /// this file instead of the stream it inherited.
    ///
    /// Required rather than derived: where a daemon's log belongs is the installer's answer
    /// (`INSTALL_DAEMON_LOG_DIR`), not something a binary should invent a path for.
    #[arg(long, value_name = "PATH")]
    pub(crate) log_file: Option<PathBuf>,

    /// Append a record of every process this daemon starts to this file: one JSON object per
    /// line, a `start` line when a process exists and an `end` line with its exit status or the
    /// signal that ended it. Never truncated, so a restarted daemon appends after its
    /// predecessor. Arguments are redacted and the environment is recorded as names only.
    ///
    /// Not recorded: what rust-analyzer itself starts (build scripts, the proc-macro server).
    #[arg(long, value_name = "PATH")]
    pub(crate) spawn_record: Option<PathBuf>,

    /// The rust-analyzer to run. When absent, `rust-analyzer` is looked up on this process's
    /// `PATH`.
    #[arg(long, value_name = "PATH")]
    pub(crate) rust_analyzer: Option<PathBuf>,
}

/// The operations a single-shot run can ask for, grouped as the command line that already exists
/// for them groups them.
#[derive(Subcommand)]
pub(crate) enum Operation {
    /// Restructure a tree from a JSONL plan.
    Restructure {
        #[command(subcommand)]
        command: RestructureCommand,
    },
    /// Measure a tree: coverage, CRAP, duplicate tests, complexity.
    Analyze {
        #[command(subcommand)]
        command: AnalyzeCommand,
    },
}

#[derive(Subcommand)]
pub(crate) enum RestructureCommand {
    /// Report everything wrong with a plan, without writing anything.
    Check(CheckArgs),
    /// Execute a plan against the working tree.
    Apply(ApplyArgs),
    /// Emit the range anchor covering a named run of items.
    Anchors(AnchorsArgs),
    /// Report how far a plan's journal got.
    Status(PlanArgs),
    /// Compare the tree's statement multiset against a git ref.
    Verify(VerifyArgs),
    /// Load plans into the root's store: read once, operations given ids.
    Load(LoadArgs),
    /// Flush and drop plans from the root's store.
    Unload(UnloadArgs),
    /// List the plans the root's store holds.
    Plans(WorkspaceRoot),
}

/// The tree an operation names.
///
/// Every subcommand carries it, for the reason every *request* carries it: this process serves
/// several worktrees and has no directory of its own to resolve a tree against.
#[derive(Args)]
pub(crate) struct WorkspaceRoot {
    /// Absolute path to the workspace root the operation applies to.
    #[arg(long, value_name = "DIR")]
    pub(crate) workspace_root: PathBuf,
}

#[derive(Args)]
pub(crate) struct CheckArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// Path to the JSONL plan, absolute or relative to the workspace root.
    pub(crate) plan: PathBuf,

    /// Also resolve every operation through the language server, rather than reading the text
    /// alone.
    #[arg(long)]
    pub(crate) deep: bool,

    /// Report every file the plan names that is longer than this many lines.
    #[arg(long, value_name = "LINES")]
    pub(crate) budget: Option<u32>,
}

#[derive(Args)]
pub(crate) struct ApplyArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// Path to the JSONL plan, absolute or relative to the workspace root.
    pub(crate) plan: PathBuf,

    /// Rehearse in an overlay; nothing is written.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// Continue an existing journal for this plan rather than refusing it.
    #[arg(long)]
    pub(crate) resume: bool,

    /// Start at this operation index instead of the journal's next.
    #[arg(long, value_name = "INDEX")]
    pub(crate) from: Option<u32>,

    /// Stop after this operation index.
    #[arg(long, value_name = "INDEX")]
    pub(crate) stop_after: Option<u32>,
}

#[derive(Args)]
pub(crate) struct AnchorsArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// The file the items live in, relative to the workspace root.
    pub(crate) file: PathBuf,

    /// The items the anchor must cover, in source order.
    #[arg(long, value_name = "NAMES")]
    pub(crate) items: Vec<String>,

    /// `LINE:COL` or `LINE:COL-LINE:COL`, one-based, columns counted in bytes (not characters):
    /// anchor the innermost item enclosing this position.
    #[arg(
        long,
        value_parser = tddy_code_restructuring::restructure_cli::parse_position_range,
        conflicts_with = "items"
    )]
    pub(crate) at: Option<tddy_code_restructuring::Range>,
}

/// A one-based range as the wire carries it.
fn source_range(range: tddy_code_restructuring::Range) -> SourceRange {
    SourceRange {
        start: Some(SourcePosition {
            line: range.start.line,
            column: range.start.col,
        }),
        end: Some(SourcePosition {
            line: range.end.line,
            column: range.end.col,
        }),
    }
}

#[derive(Args)]
pub(crate) struct PlanArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// Path to the JSONL plan, absolute or relative to the workspace root.
    pub(crate) plan: PathBuf,
}

#[derive(Args)]
pub(crate) struct LoadArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// The plan JSONL files to load, absolute or relative to the workspace root.
    #[arg(required = true)]
    pub(crate) plans: Vec<PathBuf>,
}

#[derive(Args)]
pub(crate) struct UnloadArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// The plans to flush and drop, absolute or relative to the workspace root.
    #[arg(required_unless_present = "all", conflicts_with = "all")]
    pub(crate) plans: Vec<PathBuf>,

    /// Flush and drop every plan the root holds.
    #[arg(long)]
    pub(crate) all: bool,
}

#[derive(Args)]
pub(crate) struct VerifyArgs {
    #[command(flatten)]
    pub(crate) root: WorkspaceRoot,

    /// The git ref to compare the working tree against.
    #[arg(long, value_name = "REF")]
    pub(crate) against: String,

    /// An `impl` retarget the author made, `OLD=NEW` (repeatable): `verify` accounts for the
    /// differences it causes instead of reporting them.
    #[arg(long = "retarget", value_name = "OLD=NEW")]
    pub(crate) retarget: Vec<String>,

    /// A call re-point the author made, `OLD=NEW` callee texts (repeatable): `verify` accounts for
    /// the differences it causes instead of reporting them.
    #[arg(long = "repoint", value_name = "OLD=NEW")]
    pub(crate) repoint: Vec<String>,

    /// A `self` the author rebound to a local, `NAME` (repeatable, one per `read_fields_through`):
    /// `verify` accounts for the differences it causes instead of reporting them.
    #[arg(long = "rebind", value_name = "NAME")]
    pub(crate) rebind: Vec<String>,

    /// Members of a type the author detached into functions, `TYPE=NAME` (repeatable, one per
    /// detached type): `verify` accounts for the differences it causes instead of reporting them.
    #[arg(long = "detach", value_name = "TYPE=NAME")]
    pub(crate) detach: Vec<String>,
}

/// One operation, as the request its RPC carries — the only form the single-shot path deals in.
#[derive(Debug)]
pub(crate) enum Requested {
    Check(CheckRequest),
    Apply(ApplyRequest),
    Anchors(AnchorsRequest),
    PlanStatus(PlanStatusRequest),
    Verify(VerifyRequest),
    LoadPlans(LoadPlansRequest),
    UnloadPlans(UnloadPlansRequest),
    ListPlans(ListPlansRequest),
    Coverage(CoverageRequest),
    Report(ReportRequest),
    DuplicateTests(DuplicateTestsRequest),
    Complexity(ComplexityRequest),
}

/// Which of the two lifetimes a command line asks for.
#[derive(Debug)]
pub(crate) enum Lifetime {
    /// Run one operation against the service in process, render it, and exit with a status.
    SingleShot(Requested),
    /// Serve that same implementation over these transports and stay alive.
    Serve(Transports),
    /// Ask whether a daemon is serving this socket, and exit. Serves nothing and runs nothing.
    Ping(PathBuf),
}

/// Where a serving process answers.
#[derive(Debug)]
pub(crate) struct Transports {
    pub(crate) grpc: Option<SocketAddr>,
    pub(crate) grpc_uds: Option<PathBuf>,
    pub(crate) stdio: bool,
}

impl Transports {
    /// Whether anything at all would be served.
    fn any(&self) -> bool {
        self.grpc.is_some() || self.grpc_uds.is_some() || self.stdio
    }
}

/// Resolve what a command line asked this process to be.
///
/// A transport argument present means serve; none means run the named operation once. **Neither is
/// an error, not a default**, the rule `tddy_sandbox_runner::resolve_workspace_tools_transport`
/// states: started with nothing to serve and nothing to do, the process would come up and wait for
/// nobody, and failing fast beats that. Both together is an error for the mirror-image reason —
/// serving would silently discard an operation the caller asked for.
pub(crate) fn lifetime_of(args: IndexDaemonArgs) -> Result<Lifetime, String> {
    // First, and before the "nothing to do" refusal below: a ping is the one lifetime that asks
    // for no transport of its own, so reading it after `transports.any()` would refuse it as a run
    // with nothing to serve. `conflicts_with_all` on the flag keeps it from arriving beside one.
    if let Some(socket) = args.ping {
        if args.operation.is_some() {
            return Err(
                "a ping and an operation ask for different lifetimes: drop the \
                        subcommand to probe a socket, or drop --ping to run the operation once"
                    .to_string(),
            );
        }
        return Ok(Lifetime::Ping(socket));
    }

    let transports = Transports {
        grpc: args.grpc,
        grpc_uds: args.grpc_uds,
        stdio: args.stdio,
    };
    match (args.operation, transports.any()) {
        (None, true) => Ok(Lifetime::Serve(transports)),
        (Some(operation), false) => Ok(Lifetime::SingleShot(requested(operation)?)),
        (Some(_), true) => Err(
            "an operation and a transport ask for different lifetimes: drop \
                                the subcommand to serve, or drop --grpc/--grpc-uds/--stdio to run \
                                the operation once"
                .to_string(),
        ),
        (None, false) => Err(
            "nothing to do and nothing to serve: name an operation to run once, \
                              or pass --grpc, --grpc-uds or --stdio to serve"
                .to_string(),
        ),
    }
}

/// The request a subcommand carries.
fn requested(operation: Operation) -> Result<Requested, String> {
    match operation {
        Operation::Restructure { command } => restructuring(command),
        Operation::Analyze { command } => analyze::requested(command),
    }
}

/// The request a `restructure` subcommand carries.
fn restructuring(command: RestructureCommand) -> Result<Requested, String> {
    Ok(match command {
        RestructureCommand::Check(check) => Requested::Check(CheckRequest {
            workspace_root: named(&check.root.workspace_root)?,
            plan: named(&check.plan)?,
            deep: check.deep,
            // Zero is "no budget report", which is what the schema means by an unset `uint32` and
            // what `operations::file_budget` reads it as.
            file_budget: check.budget.unwrap_or(0),
        }),
        RestructureCommand::Apply(apply) => Requested::Apply(ApplyRequest {
            workspace_root: named(&apply.root.workspace_root)?,
            plan: named(&apply.plan)?,
            dry_run: apply.dry_run,
            resume: apply.resume,
            from: apply.from,
            stop_after: apply.stop_after,
        }),
        RestructureCommand::Anchors(anchors) => Requested::Anchors(AnchorsRequest {
            workspace_root: named(&anchors.root.workspace_root)?,
            file: named(&anchors.file)?,
            items: anchors
                .items
                .iter()
                .flat_map(|list| tddy_code_restructuring::item_anchor::parse_item_list(list))
                .collect(),
            at: anchors.at.map(source_range),
        }),
        RestructureCommand::Status(status) => Requested::PlanStatus(PlanStatusRequest {
            workspace_root: named(&status.root.workspace_root)?,
            plan: named(&status.plan)?,
        }),
        RestructureCommand::Verify(verify) => Requested::Verify(VerifyRequest {
            workspace_root: named(&verify.root.workspace_root)?,
            against: verify.against,
            retargets: verify.retarget,
            repoints: verify.repoint,
            rebinds: verify.rebind,
            detaches: verify.detach,
        }),
        RestructureCommand::Load(load) => Requested::LoadPlans(LoadPlansRequest {
            workspace_root: named(&load.root.workspace_root)?,
            plans: load
                .plans
                .iter()
                .map(|plan| named(plan))
                .collect::<Result<_, _>>()?,
        }),
        RestructureCommand::Unload(unload) => Requested::UnloadPlans(UnloadPlansRequest {
            workspace_root: named(&unload.root.workspace_root)?,
            plans: unload
                .plans
                .iter()
                .map(|plan| named(plan))
                .collect::<Result<_, _>>()?,
            all: unload.all,
        }),
        RestructureCommand::Plans(root) => Requested::ListPlans(ListPlansRequest {
            workspace_root: named(&root.workspace_root)?,
        }),
    })
}

/// A path as the request names it.
///
/// Refused rather than converted lossily: a `String` field cannot carry a path this platform
/// allows, and silently substituting replacement characters would send the service looking for a
/// different file than the one the operator named.
fn named(path: &Path) -> Result<String, String> {
    path.to_str().map(str::to_string).ok_or_else(|| {
        format!(
            "{} is not valid UTF-8, and a request names its paths as UTF-8 text",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(argv: &[&str]) -> Result<Lifetime, String> {
        let mut all = vec!["tddy-index-daemon"];
        all.extend_from_slice(argv);
        lifetime_of(IndexDaemonArgs::parse_from(all))
    }

    fn requested_by(argv: &[&str]) -> Requested {
        match parse(argv).expect("the command line resolves") {
            Lifetime::SingleShot(requested) => requested,
            other => panic!("expected a single-shot run, got {other:?}"),
        }
    }

    fn served_by(argv: &[&str]) -> Transports {
        match parse(argv).expect("the command line resolves") {
            Lifetime::Serve(transports) => transports,
            other => panic!("expected a serving process, got {other:?}"),
        }
    }

    fn pinged_by(argv: &[&str]) -> PathBuf {
        match parse(argv).expect("the command line resolves") {
            Lifetime::Ping(socket) => socket,
            other => panic!("expected a ping, got {other:?}"),
        }
    }

    /// A ping asks for no transport of its own, so it has to be read before the refusal that
    /// catches a command line serving nothing — otherwise it is rejected as a run with nothing
    /// to do.
    #[test]
    fn a_ping_is_not_a_run_with_nothing_to_serve() {
        // Given a ping at a socket, and no transport and no subcommand beside it
        // When the command line is resolved
        let socket = pinged_by(&["--ping", "/tmp/index.sock"]);

        // Then it asks to probe that socket rather than being refused
        assert_eq!(socket, PathBuf::from("/tmp/index.sock"));
    }

    /// Serving and probing are different lifetimes, and a command line asking for both has said
    /// two things. `conflicts_with_all` refuses it at the parser rather than letting one win.
    #[test]
    fn a_ping_beside_a_transport_is_refused_by_the_command_line() {
        // Given a ping and a transport together
        let parsed = IndexDaemonArgs::try_parse_from([
            "tddy-index-daemon",
            "--ping",
            "/tmp/index.sock",
            "--grpc-uds",
            "/tmp/serve.sock",
        ]);

        // Then the command line refuses it
        assert!(parsed.is_err(), "a ping and a transport were both accepted");
    }

    #[test]
    fn a_subcommand_with_no_transport_runs_once() {
        // Given a check with no transport argument
        // When the command line is resolved
        let requested = requested_by(&[
            "restructure",
            "check",
            "--workspace-root",
            "/trees/one",
            "plan.jsonl",
        ]);

        // Then it is the check request, carrying the tree and the plan the operator named
        let Requested::Check(check) = requested else {
            panic!("expected a check request");
        };
        assert_eq!(
            check,
            CheckRequest {
                workspace_root: "/trees/one".to_string(),
                plan: "plan.jsonl".to_string(),
                deep: false,
                file_budget: 0,
            }
        );
    }

    #[test]
    fn a_check_carries_its_depth_and_its_file_length_budget() {
        // Given a deep check with a file-length budget
        let requested = requested_by(&[
            "restructure",
            "check",
            "--workspace-root",
            "/trees/one",
            "plan.jsonl",
            "--deep",
            "--budget",
            "500",
        ]);

        // Then both reach the request
        let Requested::Check(check) = requested else {
            panic!("expected a check request");
        };
        assert_eq!((check.deep, check.file_budget), (true, 500));
    }

    #[test]
    fn an_apply_carries_every_flag_the_request_has_a_field_for() {
        // Given an apply with every flag it takes
        let requested = requested_by(&[
            "restructure",
            "apply",
            "--workspace-root",
            "/trees/one",
            "plan.jsonl",
            "--dry-run",
            "--resume",
            "--from",
            "3",
            "--stop-after",
            "7",
        ]);

        // Then the request carries them as the values clap already parsed
        let Requested::Apply(apply) = requested else {
            panic!("expected an apply request");
        };
        assert_eq!(
            apply,
            ApplyRequest {
                workspace_root: "/trees/one".to_string(),
                plan: "plan.jsonl".to_string(),
                dry_run: true,
                resume: true,
                from: Some(3),
                stop_after: Some(7),
            }
        );
    }

    #[test]
    fn anchors_at_carries_the_position_rather_than_items() {
        // Given an anchors run over a position rather than named items
        let requested = requested_by(&[
            "restructure",
            "anchors",
            "--workspace-root",
            "/trees/one",
            "src/lib.rs",
            "--at",
            "188:9-198:11",
        ]);

        // Then the request carries the position and no items
        let Requested::Anchors(anchors) = requested else {
            panic!("expected an anchors request");
        };
        assert_eq!(
            anchors.at,
            Some(SourceRange {
                start: Some(SourcePosition {
                    line: 188,
                    column: 9
                }),
                end: Some(SourcePosition {
                    line: 198,
                    column: 11
                }),
            })
        );
        assert_eq!(anchors.items, Vec::<String>::new());
    }

    #[test]
    fn anchors_carries_the_items_as_a_list_rather_than_a_comma_joined_string() {
        // Given an anchors run over three items, spelled the way a human writes them
        let requested = requested_by(&[
            "restructure",
            "anchors",
            "--workspace-root",
            "/trees/one",
            "src/lib.rs",
            "--items",
            "One, Two ,,Three",
        ]);

        // Then the request names the three items, with neither whitespace nor an unnamed one
        let Requested::Anchors(anchors) = requested else {
            panic!("expected an anchors request");
        };
        assert_eq!(
            anchors,
            AnchorsRequest {
                workspace_root: "/trees/one".to_string(),
                file: "src/lib.rs".to_string(),
                items: vec!["One".to_string(), "Two".to_string(), "Three".to_string()],
                at: None,
            }
        );
    }

    /// A generic self type carries commas of its own, and the daemon's command line must keep them
    /// the way the in-process one does: `<Pair<A, B>>` is one item, not two broken ones.
    #[test]
    fn anchors_keeps_the_commas_of_a_generic_self_type_inside_its_item() {
        // Given an anchors run naming an impl block of a generic type beside two plain items
        let requested = requested_by(&[
            "restructure",
            "anchors",
            "--workspace-root",
            "/trees/one",
            "src/lib.rs",
            "--items",
            "One, <Pair<A, B>> ,Two",
        ]);

        // Then the request names three items, the generic one whole
        let Requested::Anchors(anchors) = requested else {
            panic!("expected an anchors request");
        };
        assert_eq!(
            anchors.items,
            vec![
                "One".to_string(),
                "<Pair<A, B>>".to_string(),
                "Two".to_string()
            ]
        );
    }

    #[test]
    fn verify_carries_the_tree_the_ref_and_the_retargets_it_is_told_of() {
        // Given a verify against a ref, told of two retargets
        let requested = requested_by(&[
            "restructure",
            "verify",
            "--workspace-root",
            "/trees/one",
            "--against",
            "HEAD~1",
            "--retarget",
            "Host=Roster",
            "--retarget",
            "Old=New",
        ]);

        // Then the tree, the ref and both retargets, in the order given, are the whole request
        let Requested::Verify(verify) = requested else {
            panic!("expected a verify request");
        };
        assert_eq!(
            verify,
            VerifyRequest {
                workspace_root: "/trees/one".to_string(),
                against: "HEAD~1".to_string(),
                retargets: vec!["Host=Roster".to_string(), "Old=New".to_string()],
                repoints: Vec::new(),
                rebinds: Vec::new(),
                detaches: Vec::new(),
            }
        );
    }

    #[test]
    fn verify_carries_the_repoints_it_is_told_of_beside_the_retargets() {
        // Given a verify against a ref, told of a retarget and of two call re-points
        let requested = requested_by(&[
            "restructure",
            "verify",
            "--workspace-root",
            "/trees/one",
            "--against",
            "HEAD~1",
            "--retarget",
            "Host=Roster",
            "--repoint",
            ".slot=.peer.slot",
            "--repoint",
            "self.dir_for=lookup::dir_for",
        ]);

        // Then both lists reach the request, each in the order given
        let Requested::Verify(verify) = requested else {
            panic!("expected a verify request");
        };
        assert_eq!(
            (verify.retargets, verify.repoints),
            (
                vec!["Host=Roster".to_string()],
                vec![
                    ".slot=.peer.slot".to_string(),
                    "self.dir_for=lookup::dir_for".to_string()
                ]
            )
        );
    }

    #[test]
    fn verify_carries_the_detaches_it_is_told_of_beside_the_rebinds() {
        // Given a verify against a ref, told of a rebind and of two detaches
        let requested = requested_by(&[
            "restructure",
            "verify",
            "--workspace-root",
            "/trees/one",
            "--against",
            "HEAD~1",
            "--rebind",
            "state",
            "--detach",
            "Host=session",
            "--detach",
            "Roster=roster",
        ]);

        // Then both lists reach the request, each in the order given
        let Requested::Verify(verify) = requested else {
            panic!("expected a verify request");
        };
        assert_eq!(
            (verify.rebinds, verify.detaches),
            (
                vec!["state".to_string()],
                vec!["Host=session".to_string(), "Roster=roster".to_string()]
            )
        );
    }

    #[test]
    fn verify_carries_the_rebinds_it_is_told_of_beside_the_repoints_and_the_retargets() {
        // Given a verify against a ref, told of a retarget, a call re-point and two rebinds
        let requested = requested_by(&[
            "restructure",
            "verify",
            "--workspace-root",
            "/trees/one",
            "--against",
            "HEAD~1",
            "--retarget",
            "Host=Roster",
            "--repoint",
            ".slot=.peer.slot",
            "--rebind",
            "state",
            "--rebind",
            "backend",
        ]);

        // Then all three lists reach the request, each in the order given
        let Requested::Verify(verify) = requested else {
            panic!("expected a verify request");
        };
        assert_eq!(
            (verify.retargets, verify.repoints, verify.rebinds),
            (
                vec!["Host=Roster".to_string()],
                vec![".slot=.peer.slot".to_string()],
                vec!["state".to_string(), "backend".to_string()]
            )
        );
    }

    #[test]
    fn status_asks_for_one_plan_under_one_tree() {
        // Given a status for a plan
        let requested = requested_by(&[
            "restructure",
            "status",
            "--workspace-root",
            "/trees/one",
            "plan.jsonl",
        ]);

        // Then the request names both
        let Requested::PlanStatus(status) = requested else {
            panic!("expected a plan status request");
        };
        assert_eq!(
            status,
            PlanStatusRequest {
                workspace_root: "/trees/one".to_string(),
                plan: "plan.jsonl".to_string(),
            }
        );
    }

    #[test]
    fn an_analyze_coverage_run_names_the_crate_to_instrument_and_where_to_write() {
        // Given a capture of one crate into a directory the operator chose
        let requested = requested_by(&[
            "analyze",
            "coverage",
            "--workspace-root",
            "/trees/one",
            "--path",
            "packages/tddy-daemon",
            "--coverage-dir",
            "coverage",
        ]);

        // Then the request carries both, because only the caller knows where it keeps a capture
        let Requested::Coverage(coverage) = requested else {
            panic!("expected a coverage request");
        };
        assert_eq!(
            coverage,
            CoverageRequest {
                workspace_root: "/trees/one".to_string(),
                crate_path: "packages/tddy-daemon".to_string(),
                coverage_dir: "coverage".to_string(),
            }
        );
    }

    #[test]
    fn a_report_names_both_the_capture_it_reads_and_the_tree_it_scores() {
        // Given a report over a capture, scoring a tree that is not the crate captured
        let requested = requested_by(&[
            "analyze",
            "report",
            "--workspace-root",
            "/trees/one",
            "--coverage-dir",
            "coverage",
            "--path",
            "packages",
        ]);

        // Then both reach the request as separate paths, which is what makes a CRAP score possible
        let Requested::Report(report) = requested else {
            panic!("expected a report request");
        };
        assert_eq!(
            report,
            ReportRequest {
                workspace_root: "/trees/one".to_string(),
                coverage_dir: "coverage".to_string(),
                crate_path: "packages".to_string(),
            }
        );
    }

    #[test]
    fn duplicate_tests_carries_the_thresholds_it_was_given() {
        // Given a detection with both thresholds and the test sources counted in
        let requested = requested_by(&[
            "analyze",
            "duplicate-tests",
            "--workspace-root",
            "/trees/one",
            "--coverage-dir",
            "coverage",
            "--out",
            "coverage/dup",
            "--min-signature",
            "3",
            "--subset-ratio",
            "0.8",
            "--include-test-sources",
        ]);

        // Then every threshold crosses as given — the service takes them literally, so a command
        // line that rounded or re-defaulted one would ask a different question than it printed
        let Requested::DuplicateTests(duplicates) = requested else {
            panic!("expected a duplicate tests request");
        };
        assert_eq!(
            duplicates,
            DuplicateTestsRequest {
                workspace_root: "/trees/one".to_string(),
                coverage_dir: "coverage".to_string(),
                out_dir: "coverage/dup".to_string(),
                min_signature: 3,
                subset_ratio: 0.8,
                include_test_sources: true,
            }
        );
    }

    /// The service has no default for `out_dir` and must not invent one, so the command line
    /// resolves it — beside the capture it reports on, which is where `tddy-tools analyze` writes.
    #[test]
    fn duplicate_tests_writes_beside_the_capture_when_no_output_directory_is_named() {
        // Given a detection with no --out
        let requested = requested_by(&[
            "analyze",
            "duplicate-tests",
            "--workspace-root",
            "/trees/one",
            "--coverage-dir",
            "coverage",
        ]);

        // Then the output directory sits under the capture directory, named for what it holds
        let Requested::DuplicateTests(duplicates) = requested else {
            panic!("expected a duplicate tests request");
        };
        assert_eq!(duplicates.out_dir, "coverage/duplicate-tests");
    }

    #[test]
    fn complexity_asks_about_one_file_under_one_tree() {
        // Given a complexity run over a single file
        let requested = requested_by(&[
            "analyze",
            "complexity",
            "--workspace-root",
            "/trees/one",
            "src/lib.rs",
        ]);

        // Then the file and the tree are the whole request
        let Requested::Complexity(complexity) = requested else {
            panic!("expected a complexity request");
        };
        assert_eq!(
            complexity,
            ComplexityRequest {
                workspace_root: "/trees/one".to_string(),
                file: "src/lib.rs".to_string(),
            }
        );
    }

    #[test]
    fn a_transport_with_no_subcommand_serves() {
        // Given both transports at once
        let transports = served_by(&["--stdio", "--grpc", "127.0.0.1:7777"]);

        // Then both are served: neither flag is a default for the other, so passing both must not
        // silently pick one
        assert_eq!(
            (transports.stdio, transports.grpc),
            (
                true,
                Some("127.0.0.1:7777".parse().expect("a socket address"))
            )
        );
    }

    #[test]
    fn a_unix_socket_is_a_transport_of_its_own() {
        // Given only a socket path
        let transports = served_by(&["--grpc-uds", "/run/tddy/index.sock"]);

        // Then that is what is served, with no port and no stdio
        assert_eq!(
            (transports.grpc_uds, transports.grpc, transports.stdio),
            (Some(PathBuf::from("/run/tddy/index.sock")), None, false)
        );
    }

    /// The rule `resolve_workspace_tools_transport` states: a process with no transport at all
    /// would serve nobody, and failing fast beats coming up and waiting forever.
    #[test]
    fn refuses_a_command_line_with_neither_an_operation_nor_a_transport() {
        // Given nothing to do and nothing to serve
        // When the command line is resolved
        let refusal = parse(&[]).expect_err("a process that serves nobody must not come up");

        // Then the refusal names both ways out
        assert_eq!(
            refusal,
            "nothing to do and nothing to serve: name an operation to run once, or pass --grpc, \
             --grpc-uds or --stdio to serve"
        );
    }

    /// The mirror image: serving would discard the operation, so the ambiguity is refused rather
    /// than resolved in favour of one of them.
    #[test]
    fn refuses_a_command_line_asking_to_serve_and_to_run_an_operation_at_once() {
        // Given an operation and a transport together
        let refusal = parse(&[
            "--stdio",
            "restructure",
            "status",
            "--workspace-root",
            "/trees/one",
            "plan.jsonl",
        ])
        .expect_err("two lifetimes at once are refused");

        // Then the refusal says which argument to drop for which lifetime
        assert!(
            refusal.contains("ask for different lifetimes"),
            "the refusal did not name the ambiguity: {refusal}"
        );
    }
}
