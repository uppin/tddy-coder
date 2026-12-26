//! **Home worktrees** of a project's project-home and orchestrator sessions
//! (`#project-home` 4/7): dedicated checkouts, detached at the project's main branch ref, under
//! the project's worktrees root — each session its own at `<worktrees root>/<project_id>/homes/
//! <session_id>` (`ensure_session_home_worktree`), so no session's removal can take another's
//! checkout with it, and the one shared home sessions were placed on before that
//! (`<worktrees root>/<project_id>/home`, `ensure_home_worktree`) remains only as the legacy
//! state a resumed session migrates out of. A home worktree is fast-forwarded to the fetched ref
//! before its session resumes or is refreshed.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home session.

use std::fmt;
use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

/// Why a home worktree could not be created or brought current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeWorktreeError {
    /// `main_branch_ref` does not resolve in the main repository after fetching it.
    UnknownRef(String),
    /// A path exists where the home worktree belongs, and it is not that worktree.
    PathTaken(PathBuf),
    /// A git command failed; the message is git's.
    Git(String),
}

impl fmt::Display for HomeWorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRef(r) => write!(f, "main branch ref {r} does not resolve"),
            Self::PathTaken(p) => write!(f, "{} exists and is not the home worktree", p.display()),
            Self::Git(msg) => write!(f, "git failed: {msg}"),
        }
    }
}

impl std::error::Error for HomeWorktreeError {}

/// The home worktree's path for `project_id` under `worktrees_root`.
pub fn home_worktree_path(worktrees_root: &Path, project_id: &str) -> PathBuf {
    worktrees_root.join(project_id).join("home")
}

/// The home worktree the session `session_id` of `project_id` works in, under `worktrees_root`:
/// one detached checkout per project-home or orchestrator session, so no session's removal can
/// take another's checkout with it.
pub fn session_home_worktree_path(
    worktrees_root: &Path,
    project_id: &str,
    session_id: &str,
) -> PathBuf {
    worktrees_root
        .join(project_id)
        .join("homes")
        .join(session_id)
}

/// The area under `worktrees_root` that holds every session's own home worktree of `project_id`.
pub fn session_home_worktrees_root(worktrees_root: &Path, project_id: &str) -> PathBuf {
    worktrees_root.join(project_id).join("homes")
}

/// Create the home worktree (detached at the fetched `main_branch_ref`) unless it already exists,
/// and return its path. An existing home worktree is returned untouched.
pub fn ensure_home_worktree(
    git: &GitProgram,
    main_repo: &Path,
    worktrees_root: &Path,
    project_id: &str,
    main_branch_ref: &str,
) -> Result<PathBuf, HomeWorktreeError> {
    ensure_home_worktree_on(
        git,
        &tddy_fs::DiskFs,
        main_repo,
        worktrees_root,
        project_id,
        main_branch_ref,
    )
}

/// [`ensure_home_worktree`] through the filesystem port.
pub fn ensure_home_worktree_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    main_repo: &Path,
    worktrees_root: &Path,
    project_id: &str,
    main_branch_ref: &str,
) -> Result<PathBuf, HomeWorktreeError> {
    ensure_detached_worktree_at(
        git,
        fs,
        main_repo,
        home_worktree_path(worktrees_root, project_id),
        main_branch_ref,
    )
}

/// Create the session's own home worktree for `session_id` of `project_id` — detached at the
/// fetched `main_branch_ref` — unless it already exists, and return its path. An existing one is
/// returned untouched: it is this session's alone, and whatever state it is in is the session's
/// own to have a refresh bring current.
pub fn ensure_session_home_worktree(
    git: &GitProgram,
    main_repo: &Path,
    worktrees_root: &Path,
    project_id: &str,
    session_id: &str,
    main_branch_ref: &str,
) -> Result<PathBuf, HomeWorktreeError> {
    ensure_detached_worktree_at(
        git,
        &tddy_fs::DiskFs,
        main_repo,
        session_home_worktree_path(worktrees_root, project_id, session_id),
        main_branch_ref,
    )
}

/// Create a detached worktree at `home` from the fetched `main_branch_ref` unless it already
/// exists, and return its path. An existing one is returned only when it is `main_repo`'s linked
/// worktree; anything else at that path is `PathTaken`.
fn ensure_detached_worktree_at(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    main_repo: &Path,
    home: PathBuf,
    main_branch_ref: &str,
) -> Result<PathBuf, HomeWorktreeError> {
    if fs.exists(&home) {
        return if is_linked_worktree_of(git, fs, main_repo, &home)? {
            Ok(home)
        } else {
            Err(HomeWorktreeError::PathTaken(home))
        };
    }
    fetch_ref(git, main_repo, main_branch_ref)?;
    resolve_ref(git, main_repo, main_branch_ref)?;
    if let Some(parent) = home.parent() {
        fs.create_dir_all(parent)
            .map_err(|e| HomeWorktreeError::Git(e.to_string()))?;
    }
    let home_arg = home.to_string_lossy().into_owned();
    git_in(
        git,
        main_repo,
        &["worktree", "add", "--detach", &home_arg, main_branch_ref],
    )?;
    Ok(home)
}

/// Fetch `main_branch_ref` and move the detached home worktree to it. Only ever a fast-forward:
/// the home worktree has no commits of its own, so anything else is an error, not a reset.
pub fn fast_forward_home_worktree(
    git: &GitProgram,
    home: &Path,
    main_branch_ref: &str,
) -> Result<(), HomeWorktreeError> {
    fetch_ref(git, home, main_branch_ref)?;
    resolve_ref(git, home, main_branch_ref)?;
    git_in(git, home, &["merge", "--ff-only", main_branch_ref]).map(|_| ())
}

/// Whether `path` is one of `main_repo`'s linked worktrees.
fn is_linked_worktree_of(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    main_repo: &Path,
    path: &Path,
) -> Result<bool, HomeWorktreeError> {
    let listing = git_in(git, main_repo, &["worktree", "list", "--porcelain"])?;
    let wanted = fs.canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Ok(listing
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .any(|listed| {
            fs.canonicalize(Path::new(listed))
                .unwrap_or_else(|_| PathBuf::from(listed))
                == wanted
        }))
}

/// Fetch the branch `main_branch_ref` (`<remote>/<branch>`) names from its remote. A ref whose
/// first segment is no remote of this repository (a local branch) has nothing to fetch.
pub(crate) fn fetch_ref(
    git: &GitProgram,
    repo: &Path,
    main_branch_ref: &str,
) -> Result<(), HomeWorktreeError> {
    let Some((remote, branch)) = main_branch_ref.split_once('/') else {
        return Ok(());
    };
    let remotes = git_in(git, repo, &["remote"])?;
    if !remotes.lines().any(|r| r == remote) {
        return Ok(());
    }
    git_in(git, repo, &["fetch", "--quiet", remote, branch]).map(|_| ())
}

fn resolve_ref(
    git: &GitProgram,
    repo: &Path,
    main_branch_ref: &str,
) -> Result<(), HomeWorktreeError> {
    let spec = format!("{main_branch_ref}^{{commit}}");
    git_in(git, repo, &["rev-parse", "--verify", "--quiet", &spec])
        .map(|_| ())
        .map_err(|_| HomeWorktreeError::UnknownRef(main_branch_ref.to_string()))
}

pub(crate) fn git_in(
    git: &GitProgram,
    cwd: &Path,
    args: &[&str],
) -> Result<String, HomeWorktreeError> {
    let output = git
        .command()
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| HomeWorktreeError::Git(format!("git {}: {e}", args.join(" "))))?;
    if !output.status.success() {
        return Err(HomeWorktreeError::Git(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
