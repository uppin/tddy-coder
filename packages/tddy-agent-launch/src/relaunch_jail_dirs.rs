use tddy_git_exec_contract::GitProgram;
use tddy_session_agents::roster_replacement::roster_replacement_pairs;

use tddy_rpc::Status;

use std::path::PathBuf;

use std::path::Path;

pub(super) fn prepare_relaunch_dirs(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf, PathBuf), Status> {
    let sandbox_root = session_dir.join("sandbox");
    let egress_dir = session_dir.join("egress");
    fs.create_dir_all(&sandbox_root.join(".work").join("home"))
        .map_err(|e| Status::internal(format!("mkdir sandbox scratch: {e}")))?;
    fs.create_dir_all(&sandbox_root.join(".work").join("tmp"))
        .map_err(|e| Status::internal(format!("mkdir sandbox tmp: {e}")))?;
    fs.create_dir_all(&sandbox_root.join("context"))
        .map_err(|e| Status::internal(format!("mkdir sandbox context: {e}")))?;
    fs.create_dir_all(&egress_dir)
        .map_err(|e| Status::internal(format!("mkdir sandbox egress: {e}")))?;
    let sandbox_root = fs.canonicalize(&sandbox_root).unwrap_or(sandbox_root);
    let egress_dir = fs.canonicalize(&egress_dir).unwrap_or(egress_dir);
    let scratch_dir = sandbox_root.join(".work");
    // scratch_home (jail $HOME) is the persistent daemon-wide claude home, resolved and mounted
    // below — not a per-session dir — so auth/history persist across sessions.
    let scratch_tmp = scratch_dir.join("tmp");
    let context_dir = sandbox_root.join("context");
    Ok((
        sandbox_root,
        egress_dir,
        scratch_dir,
        scratch_tmp,
        context_dir,
    ))
}

pub(super) fn refresh_relaunch_context_dir(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    context_dirs: &dyn tddy_sandbox_api::api::ContextDirBuilder,
    worktree_path: &Path,
    agents: &[tddy_core::SessionAgentRecord],
    context_dir: &Path,
    // The context-file allow-list the jail is served: its agent's spec `context_globs`,
    // resolved by the caller from the session's agent.
    globs: &[String],
    // The agent's guidance files: its spec's `instructions.files`.
    guidance_files: &[std::path::PathBuf],
) -> Result<(), Status> {
    let replacement_pairs = roster_replacement_pairs(agents);
    let replacement_refs: Vec<Vec<&str>> = replacement_pairs
        .iter()
        .map(|(_, tools)| tools.iter().map(String::as_str).collect())
        .collect();
    let replacements: Vec<tddy_sandbox_api::api::SubagentReplacement<'_>> = replacement_pairs
        .iter()
        .zip(replacement_refs.iter())
        .map(
            |((name, _), refs)| tddy_sandbox_api::api::SubagentReplacement {
                name,
                replaced: refs,
            },
        )
        .collect();
    let glob_refs: Vec<&str> = globs.iter().map(String::as_str).collect();
    let staging = tempfile::tempdir().map_err(|e| Status::internal(e.to_string()))?;
    tddy_daemon_sandbox::sandbox_session::prepare_context_dir_with_subagent(
        git,
        fs,
        staging.path(),
        worktree_path,
        &replacements,
        tddy_sandbox_api::api::ContextAllowList {
            globs: &glob_refs,
            guidance_files,
        },
        context_dirs,
    )
    .map_err(|e| Status::internal(format!("prepare context dir: {e}")))?;
    if fs.exists(context_dir) {
        fs.remove_dir_all(context_dir)
            .map_err(|e| Status::internal(format!("clear context dir: {e}")))?;
    }
    fs.create_dir_all(context_dir)
        .map_err(|e| Status::internal(format!("mkdir context dir: {e}")))?;
    tddy_daemon_sandbox::sandbox_session::copy_dir_all(
        fs,
        staging.path(),
        context_dir,
        context_dirs,
    )
    .map_err(|e| Status::internal(format!("copy context dir: {e}")))?;
    Ok(())
}
