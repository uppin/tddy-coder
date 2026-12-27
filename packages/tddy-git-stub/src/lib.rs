//! A stub git for tests (`#bazel-rust-2` 8/19 and the stub nodes after it).
//!
//! `tddy-git-stub` implements exactly the git CLI contract the workspace's code and tests use, over
//! its own on-disk store (`.git` with `HEAD`, `refs/`, `config` and a sha1 object store), and fails
//! loudly — exit [`UNSUPPORTED_EXIT`], `tddy-git-stub: unsupported: git <argv>` on stderr — on any
//! subcommand, flag, environment variable or URL outside it. It never spawns a process and never runs
//! real git. Tests reach it through `TDDY_GIT_BIN` (`tddy-git-exec`).
//!
//! Capabilities, one stub node each: local repositories and worktrees (this crate's first node),
//! local-path remotes, diffs/patches/ignore rules, merges/rebases/stashes.

use std::io::{Read, Write};
use std::path::PathBuf;

mod args;
mod checkout;
mod commands;
mod commit;
mod config;
mod cx;
mod date;
mod diffs;
mod fail;
mod format;
mod fsutil;
mod head;
mod ident;
mod ignore;
mod index;
mod merges;
mod oid;
mod paths;
mod pathspec;
mod quote;
mod refformat;
mod refs;
mod remotes;
mod rename;
mod repo;
mod revparse;
mod stat;
mod status;
mod store;
mod tree;
mod unmerged;
mod walk;
mod wildmatch;
mod workdir;
mod worktrees;

use cx::Cx;
use fail::Fail;

/// The git release whose behaviour the goldens were recorded from.
pub const STUB_GIT_VERSION: &str = "2.43.0";

/// Exit status for anything outside the contract.
pub const UNSUPPORTED_EXIT: i32 = 2;

/// Environment variables git honours that the contract does not: their presence is refused, because
/// silently ignoring one would make the stub answer a different question than git would.
pub const REFUSED_ENV: &[&str] = &["GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES"];

/// `GIT_*` variables that change what git answers and that the stub does not implement.
/// Any `GIT_*` variable outside [`HONOURED_ENV`] is refused too: ignoring one silently would make
/// the stub answer a different question than git would.
pub const HONOURED_ENV: &[&str] = &[
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_AUTHOR_DATE",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
    "GIT_COMMITTER_DATE",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_CEILING_DIRECTORIES",
    "GIT_TERMINAL_PROMPT",
    "GIT_OPTIONAL_LOCKS",
    // The user's global and system config are never read, so these can only say "none".
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    // Local-only commands never ask for credentials or open a connection.
    "GIT_ASKPASS",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_EXEC_PATH",
    // The stub never opens an editor or a pager (`commit` without `-m` is refused), so naming one
    // changes nothing; developers and agents export `GIT_EDITOR=true` everywhere.
    "GIT_EDITOR",
    "GIT_SEQUENCE_EDITOR",
    "GIT_PAGER",
];

/// Where one output stream of an invocation goes.
pub type Sink = Box<dyn Fn(&[u8])>;

/// Where standard input comes from: everything it holds, read when first asked for.
pub type Source = Box<dyn Fn() -> Vec<u8>>;

/// What one invocation sees of its process: working directory, environment and output streams.
pub struct Context {
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub stdout: Sink,
    pub stderr: Sink,
    pub stdin: Source,
}

impl Context {
    /// The real process: its cwd, its environment, its stdout and stderr.
    pub fn from_process() -> Context {
        Context {
            cwd: std::env::current_dir().expect("the stub runs in a directory that exists"),
            env: std::env::vars().collect(),
            stdout: Box::new(|bytes| {
                let _ = std::io::stdout().write_all(bytes);
            }),
            stderr: Box::new(|bytes| {
                let _ = std::io::stderr().write_all(bytes);
            }),
            stdin: Box::new(|| {
                let mut bytes = Vec::new();
                let _ = std::io::stdin().read_to_end(&mut bytes);
                bytes
            }),
        }
    }

    pub(crate) fn env(&self, name: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The subcommands of the local capability (`#bazel-rust-2` 8/19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subcommand {
    Init,
    Config,
    Add,
    Commit,
    RevParse,
    Branch,
    Checkout,
    Switch,
    Status,
    Log,
    SymbolicRef,
    ForEachRef,
    UpdateRef,
    ShowRef,
    Show,
    CatFile,
    LsFiles,
    LsTree,
    WriteTree,
    CommitTree,
    Reset,
    Clean,
    Mv,
    Rm,
    ReadTree,
    Worktree,
    Diff,
    Apply,
    CheckIgnore,
    RevList,
    MergeBase,
    DiffTree,
    Remote,
    Push,
    Fetch,
    Clone,
    LsRemote,
    Pull,
    UpdateIndex,
    PackRefs,
    CountObjects,
    Merge,
    MergeTree,
    Rebase,
    Stash,
}

impl Subcommand {
    /// The subcommand named `word`, when it is in the contract.
    pub fn parse(word: &str) -> Option<Subcommand> {
        use Subcommand::*;
        Some(match word {
            "init" => Init,
            "config" => Config,
            "add" => Add,
            "commit" => Commit,
            "rev-parse" => RevParse,
            "branch" => Branch,
            "checkout" => Checkout,
            "switch" => Switch,
            "status" => Status,
            "log" => Log,
            "symbolic-ref" => SymbolicRef,
            "for-each-ref" => ForEachRef,
            "update-ref" => UpdateRef,
            "show-ref" => ShowRef,
            "show" => Show,
            "cat-file" => CatFile,
            "ls-files" => LsFiles,
            "ls-tree" => LsTree,
            "write-tree" => WriteTree,
            "commit-tree" => CommitTree,
            "reset" => Reset,
            "clean" => Clean,
            "mv" => Mv,
            "rm" => Rm,
            "read-tree" => ReadTree,
            "worktree" => Worktree,
            "diff" => Diff,
            "apply" => Apply,
            "check-ignore" => CheckIgnore,
            "rev-list" => RevList,
            "merge-base" => MergeBase,
            "diff-tree" => DiffTree,
            "remote" => Remote,
            "push" => Push,
            "fetch" => Fetch,
            "clone" => Clone,
            "ls-remote" => LsRemote,
            "pull" => Pull,
            "update-index" => UpdateIndex,
            "pack-refs" => PackRefs,
            "count-objects" => CountObjects,
            "merge" => Merge,
            "merge-tree" => MergeTree,
            "rebase" => Rebase,
            "stash" => Stash,
            _ => return None,
        })
    }
}

/// Global options before the subcommand that the contract accepts.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GlobalOptions {
    /// `-C <dir>`, possibly repeated (each relative to the previous).
    pub dirs: Vec<String>,
    /// `-c <key>=<value>`, in order.
    pub config: Vec<(String, String)>,
}

/// Run one invocation: `args` are git's arguments (without the program name). Returns the exit status.
pub fn run(args: &[String], ctx: &Context) -> i32 {
    if let Some(name) = REFUSED_ENV.iter().find(|name| ctx.env(name).is_some()) {
        return refuse(
            ctx,
            args,
            &format!("environment variable {name} is not supported"),
        );
    }
    if let Some(why) = unsupported_env(ctx) {
        return refuse(ctx, args, &why);
    }
    // Suites probe `git --version` before they start; the stub names itself instead of claiming to be a git release.
    if args == ["--version"] {
        (ctx.stdout)(format!("git version {STUB_GIT_VERSION} (tddy-git-stub)\n").as_bytes());
        return 0;
    }
    let (mut globals, rest) = match parse_globals(args) {
        Ok(parsed) => parsed,
        Err(why) => return refuse(ctx, args, &why),
    };
    match config::env_config_entries(&ctx.env) {
        Ok(mut env_cfg) => {
            env_cfg.extend(globals.config);
            globals.config = env_cfg;
        }
        Err(why) => return refuse(ctx, args, &why),
    }
    let Some((word, sub_args)) = rest.split_first() else {
        return refuse(ctx, args, "no subcommand");
    };
    let Some(sub) = Subcommand::parse(word) else {
        return refuse(
            ctx,
            args,
            &format!("subcommand `{word}` is not in the contract"),
        );
    };
    dispatch(sub, &globals, sub_args, ctx, args)
}

fn parse_globals(args: &[String]) -> Result<(GlobalOptions, &[String]), String> {
    let mut globals = GlobalOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-C" => {
                let dir = args.get(i + 1).ok_or("-C needs a directory")?;
                globals.dirs.push(dir.clone());
                i += 2;
            }
            "-c" => {
                let pair = args.get(i + 1).ok_or("-c needs key=value")?;
                let (k, v) = pair.split_once('=').ok_or("-c needs key=value")?;
                globals.config.push((k.to_string(), v.to_string()));
                i += 2;
            }
            // Pathspec magic is refused wholesale, so "paths are literal" is already the stub's only mode.
            "--literal-pathspecs" | "--no-pager" | "--no-optional-locks" => i += 1,
            flag if flag.starts_with('-') => {
                return Err(format!("global option `{flag}` is not in the contract"))
            }
            _ => break,
        }
    }
    Ok((globals, &args[i..]))
}

fn refuse(ctx: &Context, args: &[String], why: &str) -> i32 {
    let message = format!(
        "tddy-git-stub: unsupported: git {} ({why}; the contract lives in packages/tddy-git-stub)\n",
        args.join(" ")
    );
    (ctx.stderr)(message.as_bytes());
    UNSUPPORTED_EXIT
}

/// Why the environment is outside the contract, if it is.
fn unsupported_env(ctx: &Context) -> Option<String> {
    for (name, _) in &ctx.env {
        if !name.starts_with("GIT_")
            || HONOURED_ENV.contains(&name.as_str())
            || config::is_config_env_var(name)
        {
            continue;
        }
        return Some(format!("environment variable {name} is not supported"));
    }
    for name in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
        if ctx.env(name).is_some_and(|v| v != "/dev/null") {
            return Some(format!(
                "{name} must be /dev/null: the stub never reads a config file outside the repository"
            ));
        }
    }
    None
}

fn dispatch(
    sub: Subcommand,
    globals: &GlobalOptions,
    args: &[String],
    ctx: &Context,
    argv: &[String],
) -> i32 {
    if matches!(
        sub,
        Subcommand::Remote
            | Subcommand::Push
            | Subcommand::Fetch
            | Subcommand::Clone
            | Subcommand::LsRemote
            | Subcommand::Pull
    ) {
        let outcome = Cx::new(ctx, globals).and_then(|cx| remotes::run_cx(sub, &cx, args));
        let Err(fail) = outcome else {
            return 0;
        };
        return match fail {
            Fail::Fatal(message) => report(ctx, &format!("fatal: {message}\n"), 128),
            Fail::Error(code, message) => report(ctx, &format!("error: {message}\n"), code),
            Fail::Raw(code, text) => report(ctx, &text, code),
            Fail::Silent(code) => code,
            Fail::Usage(message) => report(ctx, &format!("error: {message}\n"), 129),
            Fail::Refuse(why) => refuse(ctx, argv, &why),
        };
    }
    let outcome = Cx::new(ctx, globals).and_then(|cx| commands::run(sub, &cx, args));
    let Err(fail) = outcome else {
        return 0;
    };
    match fail {
        Fail::Fatal(message) => report(ctx, &format!("fatal: {message}\n"), 128),
        Fail::Error(code, message) => report(ctx, &format!("error: {message}\n"), code),
        Fail::Raw(code, text) => report(ctx, &text, code),
        Fail::Silent(code) => code,
        Fail::Usage(message) => report(ctx, &format!("error: {message}\n"), 129),
        Fail::Refuse(why) => refuse(ctx, argv, &why),
    }
}

fn report(ctx: &Context, text: &str, code: i32) -> i32 {
    (ctx.stderr)(text.as_bytes());
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn repeated_dash_c_options_are_kept_in_order() {
        // Given
        let argv = args(&["-C", "a", "-C", "b", "-c", "user.name=t", "status"]);
        // When
        let (globals, rest) = parse_globals(&argv).unwrap();
        // Then
        assert_eq!(globals.dirs, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(
            globals.config,
            vec![("user.name".to_string(), "t".to_string())]
        );
        assert_eq!(rest, &argv[6..]);
    }

    #[test]
    fn a_dash_c_without_key_value_is_an_error() {
        // Given
        let argv = args(&["-c", "nokey", "status"]);
        // When
        let parsed = parse_globals(&argv);
        // Then
        assert!(parsed.is_err());
    }

    #[test]
    fn every_local_subcommand_parses_and_a_remote_one_does_not() {
        // Given
        let words = [
            "init",
            "rev-parse",
            "worktree",
            "for-each-ref",
            "commit-tree",
        ];
        // When
        let parsed: Vec<_> = words.iter().map(|w| Subcommand::parse(w)).collect();
        // Then
        assert!(parsed.iter().all(Option::is_some), "{parsed:?}");
        assert_eq!(Subcommand::parse("bisect"), None);
    }
}
