//! An orchestrator's read reach (`#orchestra` 1/9): the roots its `Read`, `Grep` and `Glob` may
//! answer from. The daemon builds a [`ReadReach`] per call from every tddy worktree on the host, the
//! coding agents' declared home directories and the session's grants; this module only applies it.
//!
//! A relative path keeps meaning the caller's own home worktree. An absolute path is answered when
//! it lies inside a root, after symlinks are resolved; anything else is refused with a message that
//! names `RequestPathAccess`, the tool that asks the operator for more.
//!
//! Inside another tddy worktree, only what git lists is readable — tracked and
//! untracked-but-not-ignored files — so `.git` and every git-ignored path (a local `.env`) stay
//! hidden, as they do in `ReadSessionWorktree`. Agent homes and granted paths are read as-is.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use tddy_git_exec_contract::GitProgram;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::removal::no_worktree_operations;

use crate::ToolOutcome;

/// The tool an orchestrator asks the operator for a path outside its reach with.
pub const REQUEST_PATH_ACCESS_TOOL: &str = "RequestPathAccess";

/// The tools answered through a [`ReadReach`] rather than a single worktree root.
pub fn is_reach_tool(tool_name: &str) -> bool {
    matches!(tool_name, "Read" | "Grep" | "Glob")
}

/// The roots one orchestrator call may read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadReach {
    home: PathBuf,
    roots: Vec<PathBuf>,
    /// Other tddy worktrees: readable only where git lists the path.
    worktrees: Option<ListedWorktrees>,
}

/// Worktrees readable only through git's listing, and the git that lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ListedWorktrees {
    git: GitProgram,
    roots: Vec<PathBuf>,
}

impl ReadReach {
    /// A reach whose relative paths resolve under `home` (the caller's home worktree, always in
    /// reach) and whose absolute paths may lie under `home` or any of `roots`. Roots are compared
    /// with symlinks resolved, so each is canonicalised here when it exists.
    pub fn new(home: PathBuf, roots: Vec<PathBuf>) -> Self {
        Self {
            home,
            roots: canonical_roots(roots),
            worktrees: None,
        }
    }

    /// Add tddy worktrees to the reach. A path in one (and not under the home or a plain root) is
    /// readable only when git lists it there, so `.git` and git-ignored files stay hidden.
    pub fn with_worktrees(mut self, git: GitProgram, worktrees: Vec<PathBuf>) -> Self {
        self.worktrees = Some(ListedWorktrees {
            git,
            roots: canonical_roots(worktrees),
        });
        self
    }

    /// The caller's home worktree.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Every root besides the home and the worktrees, in the order given.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// The tddy worktrees in reach, if any were added.
    fn listed_worktrees(&self) -> impl Iterator<Item = &PathBuf> {
        self.worktrees.iter().flat_map(|listed| &listed.roots)
    }

    /// Whether `path` (absolute, symlinks resolved) lies under the home, a root or a worktree.
    /// Containment is by path component, so `/srv/repo-sibling` is not inside `/srv/repo`.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.home)
            || self
                .roots
                .iter()
                .chain(self.listed_worktrees())
                .any(|root| path.starts_with(root))
    }

    /// Whether a resolved, in-reach `path` may be read: anything under a plain root, and anything
    /// under the home unless a deeper worktree holds it; otherwise only what git lists, as `files`
    /// reads it, in the deepest worktree holding it. Without `files` such a path is refused.
    pub fn check_listed(
        &self,
        files: Option<&dyn WorktreeFiles>,
        path: &Path,
    ) -> Result<(), String> {
        self.check_listed_with(files, path, &mut ListingCache::default())
    }

    fn check_listed_with(
        &self,
        files: Option<&dyn WorktreeFiles>,
        path: &Path,
        cache: &mut ListingCache,
    ) -> Result<(), String> {
        if self.roots.iter().any(|root| path.starts_with(root)) {
            return Ok(());
        }
        let Some(listed) = self.worktrees.as_ref() else {
            return Ok(());
        };
        let worktree = listed
            .roots
            .iter()
            .filter(|worktree| path.starts_with(worktree))
            .max_by_key(|worktree| worktree.components().count());
        let Some(worktree) = worktree.filter(|w| !self.home.starts_with(w)) else {
            return Ok(());
        };
        if path == worktree.as_path() || path.is_dir() {
            return Ok(());
        }
        let rel = path
            .strip_prefix(worktree)
            .map_err(|e| format!("cannot resolve path: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        if cache.listing(files, &listed.git, worktree)?.contains(&rel) {
            Ok(())
        } else {
            Err(format!(
                "{} is not a file git lists in the worktree {} (git-ignored and .git paths are hidden)",
                path.display(),
                worktree.display()
            ))
        }
    }

    /// Resolve a tool's path argument: relative under the home, absolute as given, then canonical
    /// and inside reach — or a refusal naming [`REQUEST_PATH_ACCESS_TOOL`].
    pub fn resolve(&self, arg_path: &str) -> Result<PathBuf, String> {
        let candidate = if Path::new(arg_path).is_absolute() {
            PathBuf::from(arg_path)
        } else {
            self.home.join(arg_path)
        };
        if candidate
            .components()
            .any(|component| component == Component::ParentDir)
        {
            return Err(format!(
                "path contains '..' component: {}",
                candidate.display()
            ));
        }
        // The nearest existing ancestor decides: a path that does not exist yet is judged by the
        // directory it would be created in, and a symlink anywhere on the way is followed.
        let mut existing = candidate.clone();
        while !existing.exists() {
            if !existing.pop() {
                return Err(self.refusal(&candidate));
            }
        }
        let canonical_ancestor = existing
            .canonicalize()
            .map_err(|e| format!("cannot canonicalize path: {e}"))?;
        if !self.contains(&canonical_ancestor) {
            return Err(self.refusal(&candidate));
        }
        if existing == candidate {
            return Ok(canonical_ancestor);
        }
        let missing = candidate
            .strip_prefix(&existing)
            .map_err(|e| format!("cannot resolve path: {e}"))?;
        Ok(canonical_ancestor.join(missing))
    }

    fn refusal(&self, path: &Path) -> String {
        let roots: Vec<String> = std::iter::once(&self.home)
            .chain(&self.roots)
            .chain(self.listed_worktrees())
            .map(|root| root.display().to_string())
            .collect();
        format!(
            "{} is outside the paths this session may read ({}); ask the operator for it with {}",
            path.display(),
            roots.join(", "),
            REQUEST_PATH_ACCESS_TOOL
        )
    }
}

/// Run `Read`, `Grep` or `Glob` within `reach`. Any other tool is an error outcome.
///
/// `files` lists the other worktrees; without it a path in one is refused.
pub async fn execute_in_reach_on(
    fs: &dyn tddy_fs_contract::Fs,
    files: Option<&dyn WorktreeFiles>,
    reach: &ReadReach,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    let args: serde_json::Value = match serde_json::from_str(args_json) {
        Ok(v) => v,
        Err(e) => return ToolOutcome::err(format!("invalid args_json: {e}")),
    };
    match tool_name {
        "Read" => read_in_reach(fs, files, reach, &args),
        "Grep" => grep_in_reach(reach, &args).await,
        "Glob" => glob_in_reach(files, reach, &args),
        other => ToolOutcome::err(format!("{other} is not answered within a read reach")),
    }
}

fn read_in_reach(
    fs: &dyn tddy_fs_contract::Fs,
    files: Option<&dyn WorktreeFiles>,
    reach: &ReadReach,
    args: &serde_json::Value,
) -> ToolOutcome {
    let Some(path) = args.get("path").and_then(|v| v.as_str()) else {
        return ToolOutcome::err("Read: missing 'path' argument");
    };
    match reach.resolve(path) {
        Ok(resolved) => match reach.check_listed(files, &resolved) {
            Ok(()) => crate::read_resolved(fs, &resolved, args),
            Err(e) => ToolOutcome::err(format!("Read: {e}")),
        },
        Err(e) => ToolOutcome::err(format!("Read: {e}")),
    }
}

async fn grep_in_reach(reach: &ReadReach, args: &serde_json::Value) -> ToolOutcome {
    let target = match args.get("path").and_then(|v| v.as_str()) {
        None => ".".to_string(),
        Some(path) => match reach.resolve(path) {
            Ok(resolved) => resolved.display().to_string(),
            Err(e) => return ToolOutcome::err(format!("Grep: {e}")),
        },
    };
    crate::search_tools::grep_target(reach.home(), &target, args).await
}

fn glob_in_reach(
    files: Option<&dyn WorktreeFiles>,
    reach: &ReadReach,
    args: &serde_json::Value,
) -> ToolOutcome {
    let Some(pattern) = args.get("pattern").and_then(|v| v.as_str()) else {
        return ToolOutcome::err("Glob: missing 'pattern' argument");
    };
    if let Err(e) = reach.resolve(&literal_prefix(pattern)) {
        return ToolOutcome::err(format!("Glob: {e}"));
    }
    // An entry that is a symlink out of reach, or a path git hides in another worktree, is
    // dropped, not listed.
    let cache = std::cell::RefCell::new(ListingCache::default());
    crate::search_tools::glob_where(reach.home(), args, |entry| {
        entry
            .canonicalize()
            .map(|canonical| {
                reach.contains(&canonical)
                    && reach
                        .check_listed_with(files, &canonical, &mut cache.borrow_mut())
                        .is_ok()
            })
            .unwrap_or(false)
    })
}

/// The files git lists per worktree, read once per tool call.
#[derive(Default)]
struct ListingCache(HashMap<PathBuf, HashSet<String>>);

impl ListingCache {
    fn listing(
        &mut self,
        files: Option<&dyn WorktreeFiles>,
        git: &GitProgram,
        worktree: &Path,
    ) -> Result<&HashSet<String>, String> {
        if !self.0.contains_key(worktree) {
            let files = files.ok_or_else(|| {
                no_worktree_operations("the read of the other worktree")
                    .message()
                    .to_string()
            })?;
            let listed = files
                .listed_files(git, worktree)
                .map_err(|status| status.message().to_string())?;
            self.0
                .insert(worktree.to_path_buf(), listed.into_iter().collect());
        }
        Ok(&self.0[worktree])
    }
}

/// `roots`, each canonicalised when it exists, so containment compares resolved paths.
fn canonical_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    roots
        .into_iter()
        .map(|root| root.canonicalize().unwrap_or(root))
        .collect()
}

/// The leading components of a glob `pattern` that hold no wildcard: the directory the match
/// starts from. A pattern that starts with a wildcard has none, which is the home itself.
fn literal_prefix(pattern: &str) -> String {
    let mut prefix = PathBuf::new();
    for component in Path::new(pattern).components() {
        if component
            .as_os_str()
            .to_string_lossy()
            .contains(['*', '?', '[', '{'])
        {
            break;
        }
        prefix.push(component);
    }
    if prefix.as_os_str().is_empty() {
        ".".to_string()
    } else {
        prefix.display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        home: tempfile::TempDir,
        other: tempfile::TempDir,
        outside: tempfile::TempDir,
    }

    impl World {
        fn new() -> Self {
            let world = Self {
                home: tempfile::tempdir().unwrap(),
                other: tempfile::tempdir().unwrap(),
                outside: tempfile::tempdir().unwrap(),
            };
            std::fs::write(world.home.path().join("own.txt"), "own\n").unwrap();
            std::fs::write(world.other.path().join("theirs.txt"), "theirs\n").unwrap();
            std::fs::write(world.outside.path().join("secret.txt"), "secret\n").unwrap();
            world
        }

        fn reach(&self) -> ReadReach {
            ReadReach::new(
                self.home.path().canonicalize().unwrap(),
                vec![self.other.path().canonicalize().unwrap()],
            )
        }
    }

    #[test]
    fn a_relative_path_resolves_under_the_home() {
        let world = World::new();

        let resolved = world.reach().resolve("own.txt");

        assert_eq!(
            resolved,
            Ok(world.home.path().canonicalize().unwrap().join("own.txt"))
        );
    }

    #[test]
    fn an_absolute_path_inside_a_root_resolves() {
        let world = World::new();
        let theirs = world
            .other
            .path()
            .canonicalize()
            .unwrap()
            .join("theirs.txt");

        let resolved = world.reach().resolve(theirs.to_str().unwrap());

        assert_eq!(resolved, Ok(theirs));
    }

    #[test]
    fn an_absolute_path_outside_reach_is_refused_naming_request_path_access() {
        let world = World::new();
        let secret = world.outside.path().join("secret.txt");

        let refusal = world.reach().resolve(secret.to_str().unwrap()).unwrap_err();

        assert!(refusal.contains(REQUEST_PATH_ACCESS_TOOL), "{refusal}");
    }

    #[test]
    fn a_symlink_inside_reach_pointing_outside_it_is_refused() {
        let world = World::new();
        let link = world.home.path().join("escape");
        std::os::unix::fs::symlink(world.outside.path().join("secret.txt"), &link).unwrap();

        let refusal = world.reach().resolve("escape");

        assert!(refusal.is_err(), "{refusal:?}");
    }

    #[test]
    fn contains_is_false_for_a_sibling_whose_name_extends_a_root() {
        let world = World::new();
        let root = world.other.path().canonicalize().unwrap();
        let sibling = PathBuf::from(format!("{}-sibling/file", root.display()));

        assert!(!world.reach().contains(&sibling));
    }

    #[tokio::test]
    async fn a_file_in_another_worktree_is_refused_without_the_worktree_reads() {
        // Given a worktree in reach and no way to ask git what it lists
        let world = World::new();
        let worktree = tempfile::tempdir().unwrap();
        let root = worktree.path().canonicalize().unwrap();
        std::fs::write(root.join("code.rs"), "fn main() {}\n").unwrap();
        let reach = world.reach().with_worktrees(
            tddy_workspace_bins::git_stub::git_program(),
            vec![root.clone()],
        );

        // When
        let read = execute_in_reach_on(
            &tddy_fs_testing::DiskFs,
            None,
            &reach,
            "Read",
            &serde_json::json!({ "path": root.join("code.rs") }).to_string(),
        )
        .await;

        // Then
        assert_eq!(
            (read.is_error, read.error_message.as_str()),
            (
                true,
                "Read: this daemon was given no worktree operations, so the read of the other \
                 worktree was not done"
            )
        );
    }

    #[tokio::test]
    async fn read_in_reach_returns_a_roots_file() {
        let world = World::new();
        let theirs = world
            .other
            .path()
            .canonicalize()
            .unwrap()
            .join("theirs.txt");

        let outcome = execute_in_reach_on(
            &tddy_fs_testing::DiskFs,
            None,
            &world.reach(),
            "Read",
            &serde_json::json!({ "path": theirs }).to_string(),
        )
        .await;

        assert!(!outcome.is_error, "{}", outcome.error_message);
        assert!(
            outcome.result_json.contains("theirs"),
            "{}",
            outcome.result_json
        );
    }
}
