//! The shape of the `restructure` command line, and the options one run of it asks for.
//!
//! Split from [`crate::restructure_cli`] because the two answer different questions: this module
//! is what a command line may say, and that one is what running it does and what its answer looks
//! like on a console. Nothing here prints — the front end owns the console, and a caller that is
//! not a console reaches [`crate::runner`] directly.

use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};

use crate::runner::{Command, Options};

#[derive(Parser)]
#[command(name = "restructure")]
pub struct RestructureArgs {
    #[command(subcommand)]
    pub command: RestructureCommand,
}

#[derive(Subcommand)]
pub enum RestructureCommand {
    /// Execute a JSONL refactoring plan (default).
    Apply(RestructurePlanArgs),
    /// Count journal statuses for a plan.
    Status(RestructurePlanArgs),
    /// Static (+ optional deep) preflight without writes.
    Check(RestructureCheckArgs),
    /// Emit the anchor a plan carries: an `items` anchor over named items, or with `--at` the
    /// `item` anchor of the innermost item enclosing a position.
    Anchors(RestructureAnchorsArgs),
    /// Compare statement multisets against a git ref.
    Verify(RestructureVerifyArgs),
    /// Rewrite a plan's snapshot header to the working tree as it stands.
    Snapshot(RestructureSnapshotArgs),
    /// Load plans into the index daemon, which then keeps them current and flushes them back.
    Load(RestructureLoadArgs),
    /// Flush and drop plans the index daemon holds.
    Unload(RestructureUnloadArgs),
    /// List the plans the index daemon holds.
    Plans,
    /// Load this tree's crate graph into the index daemon, so the first real request does not
    /// pay for it.
    Warm,
    /// Print the production lines of each file, as `<lines>\t<path>`: every line but those of a
    /// `#[cfg(test)]` item. Reads the files only — no server, no daemon.
    Lines(RestructureLinesArgs),
}

#[derive(Parser)]
pub struct RestructureLinesArgs {
    /// The files to measure, relative to the current directory.
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
}

#[derive(Parser)]
pub struct RestructureLoadArgs {
    /// The plan JSONL files to load.
    #[arg(required = true)]
    pub plans: Vec<PathBuf>,
}

#[derive(Parser)]
pub struct RestructureUnloadArgs {
    /// The plans to flush and drop.
    #[arg(required_unless_present = "all", conflicts_with = "all")]
    pub plans: Vec<PathBuf>,

    /// Flush and drop every plan the daemon holds for this tree.
    #[arg(long)]
    pub all: bool,
}

#[derive(Parser)]
pub struct RestructurePlanArgs {
    /// Path to the plan JSONL file.
    pub plan: PathBuf,

    #[arg(long)]
    pub dry_run: bool,

    #[arg(long)]
    pub resume: bool,

    /// Start at this operation — its index in the plan, or the id the plan store gave it.
    #[arg(long, value_name = "INDEX|ID")]
    pub from: Option<OpRef>,

    #[arg(long)]
    pub stop_after: Option<usize>,
}

/// An operation named the way `--from` takes it: by where it sits in the plan, or by the stable id
/// that survives a reorder of the plan.
///
/// Digits are an index; anything else is an id. An id made only of digits therefore cannot be
/// named, which is why the ids the store assigns are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpRef {
    Index(usize),
    Id(String),
}

impl std::str::FromStr for OpRef {
    type Err = String;

    fn from_str(text: &str) -> std::result::Result<OpRef, String> {
        if text.is_empty() {
            return Err(
                "an operation is named by its index or its id, and this names neither".into(),
            );
        }
        Ok(match text.parse::<usize>() {
            Ok(index) => OpRef::Index(index),
            Err(_) => OpRef::Id(text.to_string()),
        })
    }
}

#[derive(Parser)]
pub struct RestructureCheckArgs {
    pub plan: PathBuf,

    /// Also resolve every operation through rust-analyzer, reporting the refusals an apply would
    /// give and the blast radius of every cross-crate move.
    #[arg(long)]
    pub deep: bool,

    /// Report every file the plan names with more than this many production lines (a Rust file's
    /// lines before its `#[cfg(test)]` module; any other file's lines in full).
    #[arg(long)]
    pub budget: Option<usize>,
}

#[derive(Parser)]
pub struct RestructureAnchorsArgs {
    pub file: PathBuf,

    /// Items of the file's module, comma-separated: bare names (`Alpha`) or full paths beginning
    /// with the file's own module path (`krate::module::Alpha`). An inherent `impl` block is
    /// `<Type>` (`<Type>#2` for the second of several, counted from 1) — `Counter,<Counter>,describe`
    /// names a struct, its `impl Counter { .. }` and the function after it. Commas inside `<..>`
    /// belong to the type (`<Pair<A, B>>`).
    #[arg(long)]
    pub items: Vec<String>,

    /// `LINE:COL` or `LINE:COL-LINE:COL`, one-based, columns counted in bytes (not characters):
    /// anchor the innermost item enclosing this position, with the range relative to it.
    #[arg(long, value_parser = parse_position_range, conflicts_with = "items")]
    pub at: Option<crate::edit::Range>,
}

impl RestructureAnchorsArgs {
    /// The item names `--items` carries, one per name. What every front end sends, so none of
    /// them states the splitting rule itself: see [`crate::item_anchor::parse_item_list`].
    pub fn item_names(&self) -> Vec<String> {
        self.items
            .iter()
            .flat_map(|list| crate::item_anchor::parse_item_list(list))
            .collect()
    }
}

/// Read `LINE:COL` (a caret) or `LINE:COL-LINE:COL` (a range), one-based.
pub fn parse_position_range(text: &str) -> std::result::Result<crate::edit::Range, String> {
    let refused = || format!("`{text}` is not LINE:COL or LINE:COL-LINE:COL");
    let position = |written: &str| -> Option<crate::edit::Position> {
        let (line, col) = written.split_once(':')?;
        let (line, col) = (line.trim().parse().ok()?, col.trim().parse().ok()?);
        (line >= 1 && col >= 1).then_some(crate::edit::Position { line, col })
    };

    let (start, end) = match text.split_once('-') {
        Some((start, end)) => (position(start), position(end)),
        None => (position(text), position(text)),
    };
    match (start, end) {
        (Some(start), Some(end)) if (start.line, start.col) <= (end.line, end.col) => {
            Ok(crate::edit::Range { start, end })
        }
        _ => Err(refused()),
    }
}

#[derive(Parser)]
pub struct RestructureVerifyArgs {
    #[arg(long)]
    pub against: String,
    /// An `impl` retarget the author made, `OLD=NEW` (repeatable, one per `retarget_impl`): the
    /// differences it causes are accounted for rather than reported.
    #[arg(long = "retarget", value_name = "OLD=NEW")]
    pub retarget: Vec<String>,
    /// A call re-point the author made, `OLD=NEW` callee texts (repeatable, one per
    /// `repoint_call`): the differences it causes are accounted for rather than reported.
    #[arg(long = "repoint", value_name = "OLD=NEW")]
    pub repoint: Vec<String>,
    /// A `self` the author rebound to a local, `NAME` (repeatable, one per `read_fields_through`):
    /// the differences it causes are accounted for rather than reported.
    #[arg(long = "rebind", value_name = "NAME")]
    pub rebind: Vec<String>,
    /// Members of a type the author detached into functions over a parameter, `TYPE=NAME`
    /// (repeatable, one per detached type): the differences it causes are accounted for rather than
    /// reported. Implies `--rebind NAME`.
    #[arg(long = "detach", value_name = "TYPE=NAME")]
    pub detach: Vec<String>,
}

/// A struct of its own rather than a second use of [`RestructurePlanArgs`]: `--dry-run`,
/// `--resume`, `--from` and `--stop-after` all describe executing a plan, and a `snapshot` that
/// accepted them would take a flag it then ignored.
#[derive(Parser)]
pub struct RestructureSnapshotArgs {
    /// Path to the plan JSONL file whose header line is rewritten in place.
    pub plan: PathBuf,
}

/// The parsed subcommand as the runner's own options.
///
/// One `match` and no strings: this is what replaced `cli_vector`, which turned these same fields
/// back into `--flag value` pairs for the runner to re-parse.
///
/// What comes out is silent: where a run's live account goes is the front end's answer, installed
/// by [`crate::restructure_cli`], because the library says nothing unless a caller asks it to.
pub(crate) fn options_for(
    args: RestructureArgs,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitProgram,
) -> Options {
    match args.command {
        RestructureCommand::Apply(plan) => apply_options(plan, fs, git),
        RestructureCommand::Status(plan) => Options {
            command: Command::Status,
            target: Some(plan.plan),
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Check(check) => Options {
            command: Command::Check,
            target: Some(check.plan),
            deep: check.deep,
            budget: check.budget,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Anchors(anchors) => anchors_options(anchors, fs, git),
        RestructureCommand::Verify(verify) => Options {
            command: Command::Verify,
            against: Some(verify.against),
            retargets: verify.retarget,
            repoints: verify.repoint,
            rebinds: verify.rebind,
            detaches: verify.detach,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Snapshot(snapshot) => Options {
            command: Command::Snapshot,
            target: Some(snapshot.plan),
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Load(load) => Options {
            command: Command::Load,
            plans: load.plans,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Unload(unload) => Options {
            command: Command::Unload,
            plans: unload.plans,
            all: unload.all,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Plans => Options {
            command: Command::Plans,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Warm => Options {
            command: Command::Warm,
            ..Options::new(fs, git.clone())
        },
        RestructureCommand::Lines(lines) => Options {
            command: Command::Lines,
            files: lines.files,
            ..Options::new(fs, git.clone())
        },
    }
}

/// The options of `apply`: the plan, its flags, and where to start and stop.
fn apply_options(
    plan: RestructurePlanArgs,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitProgram,
) -> Options {
    Options {
        command: Command::Apply,
        target: Some(plan.plan),
        dry_run: plan.dry_run,
        resume: plan.resume,
        from: match &plan.from {
            Some(OpRef::Index(index)) => Some(*index),
            _ => None,
        },
        from_id: match plan.from {
            Some(OpRef::Id(id)) => Some(crate::plan::OpId(id)),
            _ => None,
        },
        stop_after: plan.stop_after,
        ..Options::new(fs, git.clone())
    }
}

/// The options of `anchors`: the file, and the items or position to anchor.
fn anchors_options(
    anchors: RestructureAnchorsArgs,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitProgram,
) -> Options {
    let items = anchors.item_names();
    Options {
        command: Command::Anchors,
        target: Some(anchors.file),
        items,
        at: anchors.at,
        ..Options::new(fs, git.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_reads_a_caret_as_an_empty_range() {
        assert_eq!(
            parse_position_range("188:9"),
            Ok(crate::edit::Range {
                start: crate::edit::Position { line: 188, col: 9 },
                end: crate::edit::Position { line: 188, col: 9 },
            })
        );
    }

    #[test]
    fn at_reads_a_range_of_two_positions() {
        assert_eq!(
            parse_position_range("188:9-198:11"),
            Ok(crate::edit::Range {
                start: crate::edit::Position { line: 188, col: 9 },
                end: crate::edit::Position { line: 198, col: 11 },
            })
        );
    }

    #[test]
    fn at_refuses_a_position_without_a_column() {
        assert_eq!(
            parse_position_range("188"),
            Err("`188` is not LINE:COL or LINE:COL-LINE:COL".to_string())
        );
    }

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
    fn an_apply_carries_its_plan_and_flags_through_as_parsed_values() {
        // Given an apply with every flag it takes
        let options = parse(&[
            "apply",
            "plan.jsonl",
            "--dry-run",
            "--resume",
            "--from",
            "3",
            "--stop-after",
            "7",
        ]);

        // Then the runner receives them as the values clap already parsed
        assert_eq!(options.command, Command::Apply);
        assert_eq!(options.target, Some(PathBuf::from("plan.jsonl")));
        assert!(options.dry_run);
        assert!(options.resume);
        assert_eq!(options.from, Some(3));
        assert_eq!(options.stop_after, Some(7));
    }

    /// `lines` names files rather than a plan, so they arrive in `files`, in the order given.
    #[test]
    fn lines_carries_the_files_it_measures() {
        // Given a `lines` naming a Rust file and a TypeScript file
        let options = parse(&["lines", "a.rs", "b.ts"]);

        // Then the runner receives both, in order, and nothing else
        assert_eq!(options.command, Command::Lines);
        assert_eq!(
            options.files,
            [PathBuf::from("a.rs"), PathBuf::from("b.ts")]
        );
        assert_eq!(options.target, None);
    }

    #[test]
    fn a_check_carries_its_depth_and_its_file_length_budget() {
        // Given a deep check with a file-length budget
        let options = parse(&["check", "plan.jsonl", "--deep", "--budget", "500"]);

        // Then the runner receives both
        assert_eq!(options.command, Command::Check);
        assert!(options.deep);
        assert_eq!(options.budget, Some(500));
    }

    #[test]
    fn an_items_comma_inside_angle_brackets_does_not_split_the_name() {
        // Given a generic self type, whose arguments are comma-separated
        let options = parse(&[
            "anchors",
            "src/lib.rs",
            "--items",
            "Pair,<Pair<A, B>>,describe",
        ]);

        // Then the impl's name stays whole
        assert_eq!(options.items, vec!["Pair", "<Pair<A, B>>", "describe"]);
    }

    #[test]
    fn anchors_carries_its_items_as_a_list_rather_than_a_comma_joined_string() {
        // Given an anchors run over three items
        let options = parse(&["anchors", "src/lib.rs", "--items", "One,Two,Three"]);

        // Then the runner receives the list, not a string it has to split again
        assert_eq!(options.command, Command::Anchors);
        assert_eq!(options.target, Some(PathBuf::from("src/lib.rs")));
        assert_eq!(options.items, vec!["One", "Two", "Three"]);
    }

    #[test]
    fn anchors_resolves_an_item_written_with_a_space_after_the_comma() {
        // Given an items list spelled the way a human writes one
        let options = parse(&["anchors", "src/lib.rs", "--items", "One, Two ,Three"]);

        // Then the runner receives the item names, not the whitespace around them
        assert_eq!(options.items, vec!["One", "Two", "Three"]);
    }

    #[test]
    fn anchors_drops_an_empty_element_rather_than_looking_for_an_unnamed_item() {
        // Given an items list with a stray comma at both ends and in the middle
        let options = parse(&["anchors", "src/lib.rs", "--items", ",One,,Two, ,"]);

        // Then only the two named items reach the runner
        assert_eq!(options.items, vec!["One", "Two"]);
    }

    #[test]
    fn verify_carries_only_the_git_ref_it_compares_against() {
        // Given a verify against a ref
        let options = parse(&["verify", "--against", "HEAD~1"]);

        // Then that ref is what the runner gets, with no plan
        assert_eq!(options.command, Command::Verify);
        assert_eq!(options.against, Some("HEAD~1".to_string()));
        assert_eq!(options.target, None);
    }

    /// Every edit to a snapshotted file invalidates the plan's header, and recomputing it by hand is
    /// a shell pipeline each author has to invent. `hash_file` is already public; what is missing is
    /// a way to ask for it.
    #[test]
    fn accepts_a_snapshot_of_the_plan_whose_header_it_rewrites() {
        // Given a snapshot of a plan
        let parsed = RestructureArgs::try_parse_from(["restructure", "snapshot", "plan.jsonl"]);

        // Then the command line accepts it, rather than leaving the author a shell pipeline to invent
        assert!(
            parsed.is_ok(),
            "the command line has no way to ask for a snapshot"
        );
    }

    /// The withdrawal is a breaking change to the command line, so it has to be a refusal rather
    /// than a flag quietly accepted and ignored: a run that still passed it would look bounded
    /// while waiting for exactly as long as its caller does.
    #[test]
    fn refuses_an_apply_that_still_passes_the_withdrawn_indexing_budget() {
        // Given an apply carrying the withdrawn flag
        let parsed = RestructureArgs::try_parse_from([
            "restructure",
            "apply",
            "plan.jsonl",
            "--indexing-budget",
            "900",
        ]);

        // Then clap refuses the run rather than parsing a number nothing honours
        assert!(parsed.is_err(), "the withdrawn flag was still accepted");
    }

    #[test]
    fn from_names_an_operation_by_its_index_or_by_its_id() {
        // Given one apply resumed at an index and another at an id
        let by_index = parse(&["apply", "plan.jsonl", "--from", "3"]);
        let by_id = parse(&["apply", "plan.jsonl", "--from", "op-7"]);

        // Then each reaches the runner as the kind of name it was
        assert_eq!(
            (by_index.from, by_index.from_id, by_id.from, by_id.from_id),
            (
                Some(3),
                None,
                None,
                Some(crate::plan::OpId("op-7".to_string()))
            )
        );
    }
}
