//! A repository as an invocation sees it: where its git directory, common directory and work tree
//! are, found the way git finds them (`GIT_DIR`, a `.git` directory or file upward from the working
//! directory, a bare directory), plus its object store and config.

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{Config, ConfigFile};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::paths::{normalize, slash};
use crate::store::Store;

pub struct Repo {
    /// This worktree's git directory (the common one for the main worktree).
    pub git_dir: PathBuf,
    /// Where objects, refs and config live — shared by every worktree.
    pub common_dir: PathBuf,
    pub work_tree: Option<PathBuf>,
    pub cwd: PathBuf,
    /// `GIT_INDEX_FILE`: a scratch index used instead of this worktree's own.
    pub index_file: Option<PathBuf>,
    /// False only for the stand-in `Repo::no_repo` builds for a plain directory.
    pub in_repo: bool,
    pub store: Store,
    pub config: Config,
}

pub const NOT_A_REPOSITORY: &str = "not a git repository (or any of the parent directories): .git";

/// Whether `dir` has the shape of a git directory.
pub fn is_git_dir(dir: &Path) -> bool {
    if !dir.join("HEAD").is_file() {
        return false;
    }
    let common = match fs::read_to_string(dir.join("commondir")) {
        Ok(text) => normalize(&dir.join(text.trim())),
        Err(_) => dir.to_path_buf(),
    };
    common.join("objects").is_dir() && common.join("refs").is_dir()
}

impl Repo {
    pub fn discover(cx: &Cx) -> R<Repo> {
        Repo::try_discover(cx)?.ok_or_else(|| Fail::fatal(NOT_A_REPOSITORY))
    }

    pub fn try_discover(cx: &Cx) -> R<Option<Repo>> {
        if let Some(dir) = cx.env("GIT_DIR") {
            let git_dir = normalize(&cx.absolute(dir));
            if !is_git_dir(&git_dir) {
                return Err(Fail::fatal(NOT_A_REPOSITORY));
            }
            let work_tree = cx.env("GIT_WORK_TREE").map(|w| normalize(&cx.absolute(w)));
            return Repo::open(cx, git_dir, work_tree.or_else(|| Some(cx.cwd.clone()))).map(Some);
        }
        if cx.env("GIT_WORK_TREE").is_some() {
            return Err(Fail::refuse(
                "GIT_WORK_TREE without GIT_DIR is not supported",
            ));
        }
        match find(cx)? {
            Some((git_dir, work_tree)) => Repo::open(cx, git_dir, work_tree).map(Some),
            None => Ok(None),
        }
    }

    pub fn open(cx: &Cx, git_dir: PathBuf, work_tree: Option<PathBuf>) -> R<Repo> {
        let git_dir = git_dir.canonicalize().unwrap_or(git_dir);
        let common_dir = match fs::read_to_string(git_dir.join("commondir")) {
            Ok(text) => {
                let joined = normalize(&git_dir.join(text.trim()));
                joined.canonicalize().unwrap_or(joined)
            }
            Err(_) => git_dir.clone(),
        };
        let config = Config::new(
            &cx.globals.config,
            Some(ConfigFile::load(&common_dir.join("config"))?),
        )?;
        let work_tree = work_tree.map(|w| w.canonicalize().unwrap_or(w));
        let bare = config.bool("core.bare") == Some(true) && work_tree_is_implicit(&git_dir);
        Ok(Repo {
            store: Store::new(common_dir.join("objects")),
            git_dir,
            common_dir,
            work_tree: if bare { None } else { work_tree },
            cwd: cx.cwd.clone(),
            index_file: cx.env("GIT_INDEX_FILE").map(|f| normalize(&cx.absolute(f))),
            in_repo: true,
            config,
        })
    }

    /// A stand-in for "no repository": `git apply` works in a plain directory, applying
    /// to the working directory with an empty index and no object store.
    pub fn no_repo(cx: &Cx) -> R<Repo> {
        let git_dir = cx.cwd.join(".git");
        Ok(Repo {
            store: Store::new(git_dir.join("objects")),
            common_dir: git_dir.clone(),
            git_dir,
            work_tree: Some(cx.cwd.clone()),
            cwd: cx.cwd.clone(),
            index_file: None,
            in_repo: false,
            config: Config::new(&cx.globals.config, None)?,
        })
    }

    pub fn is_bare(&self) -> bool {
        self.work_tree.is_none()
    }

    /// The work tree, or git's refusal for a bare repository.
    pub fn work_tree(&self) -> R<&Path> {
        self.work_tree
            .as_deref()
            .ok_or_else(|| Fail::fatal("this operation must be run in a work tree"))
    }

    /// The working directory relative to the work tree, `/`-terminated (`""` at the top; `None`
    /// when the working directory is outside it, e.g. inside `.git`).
    pub fn prefix(&self) -> Option<String> {
        let work_tree = self.work_tree.as_ref()?;
        let relative = self.cwd.strip_prefix(work_tree).ok()?;
        let text = slash(relative);
        Some(if text.is_empty() {
            text
        } else {
            format!("{text}/")
        })
    }

    pub fn is_linked_worktree(&self) -> bool {
        self.git_dir != self.common_dir
    }

    /// `name` inside this worktree's git directory or the common one, per git's split of
    /// per-worktree and shared paths.
    pub fn git_path(&self, name: &str) -> PathBuf {
        if is_per_worktree(name) {
            self.git_dir.join(name)
        } else {
            self.common_dir.join(name)
        }
    }

    pub fn index_path(&self) -> PathBuf {
        self.index_file
            .clone()
            .unwrap_or_else(|| self.git_dir.join("index"))
    }
}

/// `core.bare` only means something for a repository found as a directory of its own.
fn work_tree_is_implicit(git_dir: &Path) -> bool {
    git_dir.file_name().is_none_or(|n| n != ".git")
}

/// Paths git keeps per worktree rather than in the common directory.
pub fn is_per_worktree(name: &str) -> bool {
    const FILES: &[&str] = &[
        "HEAD",
        "index",
        "ORIG_HEAD",
        "FETCH_HEAD",
        "MERGE_HEAD",
        "MERGE_MSG",
        "MERGE_MODE",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "COMMIT_EDITMSG",
        "config.worktree",
        "gitdir",
        "commondir",
        "locked",
    ];
    FILES.contains(&name)
        || name == "logs/HEAD"
        || name.starts_with("refs/bisect")
        || name.starts_with("refs/worktree")
        || name.starts_with("rebase-")
        || name.starts_with("info/sparse-checkout")
}

/// Walk up from the working directory looking for a repository.
fn find(cx: &Cx) -> R<Option<(PathBuf, Option<PathBuf>)>> {
    let ceilings = ceiling_directories(cx);
    let mut dir = cx.cwd.clone();
    loop {
        let dot_git = dir.join(".git");
        if dot_git.is_dir() && is_git_dir(&dot_git) {
            return Ok(Some((dot_git, Some(dir))));
        }
        if dot_git.is_file() {
            let git_dir = read_gitdir_file(&dot_git)?;
            return Ok(Some((git_dir, Some(dir))));
        }
        if is_git_dir(&dir) {
            return Ok(Some((dir, None)));
        }
        let Some(parent) = dir.parent() else {
            return Ok(None);
        };
        if ceilings.iter().any(|c| c == parent) {
            return Ok(None);
        }
        dir = parent.to_path_buf();
    }
}

fn ceiling_directories(cx: &Cx) -> Vec<PathBuf> {
    cx.env("GIT_CEILING_DIRECTORIES")
        .map(|list| {
            list.split(':')
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let path = PathBuf::from(p.trim_end_matches('/'));
                    path.canonicalize().unwrap_or(path)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The directory a `.git` file (`gitdir: <path>`) points at.
pub fn read_gitdir_file(file: &Path) -> R<PathBuf> {
    let text = fs::read_to_string(file)?;
    let target = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("gitdir: "))
        .ok_or_else(|| Fail::fatal(format!("invalid gitfile format: {}", file.display())))?;
    let base = file.parent().unwrap_or(Path::new("/"));
    let path = normalize(&base.join(target.trim()));
    if !is_git_dir(&path) {
        return Err(Fail::fatal(format!(
            "not a git repository: {}",
            path.display()
        )));
    }
    Ok(path)
}
