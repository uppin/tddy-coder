use crate::git::{git, git_raw};
use crate::inherit;
use crate::worktree::conflicted_paths;
use crate::worktree::ConversationWorktree;
use crate::worktree::WorktreeError;
use std::path::Path;

impl ConversationWorktree {
    /// Apply `patch` to the caller's files 3-way and return the paths left with conflict markers.
    ///
    /// `git apply --3way` implies `--index` and refuses a file whose working copy differs from the
    /// index — exactly the caller's unstaged edits. So it runs against a scratch index in which
    /// the touched paths are refreshed from the working tree: the caller's own index is never read
    /// for its staging state and never written, and the pulled changes arrive unstaged.
    pub(crate) async fn apply_3way(
        &self,
        fs: &tddy_fs_contract::AsyncFs,
        patch: &[u8],
        touched: &[u8],
    ) -> Result<Vec<String>, WorktreeError> {
        let index = git(
            &self.git,
            &self.caller,
            ["rev-parse", "--git-path", "index"],
            &[],
            None,
        )
        .await?;
        let index = self.caller.join(index.trim());
        let scratch = inherit::scratch_path(&index);
        fs.copy(&index, &scratch)
            .await
            .map_err(|source| WorktreeError::Io {
                context: format!("seeding the scratch index from {}", index.display()),
                source,
            })?;
        let result = self.apply_with_index(patch, touched, &scratch).await;
        if let Err(error) = fs.remove_file(&scratch).await {
            log::debug!("scratch index {} not removed: {error}", scratch.display());
        }
        result
    }

    async fn apply_with_index(
        &self,
        patch: &[u8],
        touched: &[u8],
        scratch: &Path,
    ) -> Result<Vec<String>, WorktreeError> {
        let env = [("GIT_INDEX_FILE", scratch.as_os_str())];
        git(
            &self.git,
            &self.caller,
            ["update-index", "--add", "--remove", "-z", "--stdin"],
            &env,
            Some(touched),
        )
        .await?;
        let (args, applied) = git_raw(
            &self.git,
            &self.caller,
            ["apply", "--3way"],
            &env,
            Some(patch),
        )
        .await?;
        let conflicts = conflicted_paths(&applied.stderr);
        if applied.success || !conflicts.is_empty() {
            return Ok(conflicts);
        }
        Err(WorktreeError::Git {
            args,
            stderr: applied.stderr,
        })
    }
}
