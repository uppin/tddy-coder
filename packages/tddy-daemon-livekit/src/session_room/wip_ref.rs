use crate::session_room::delta_store::ActivityDelta;
use crate::session_room::git_diff::diff_between;
use log::warn;
use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, Instant};
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_daemon_kernel_config::DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
use tddy_git_exec_contract::GitProgram;
use tddy_worktree_service_api::api::host_worktrees::RoomGit;

/// The tree object of `worktree_root`'s whole working tree, staged into a temporary index.
///
/// Runs `git add -A` with `GIT_INDEX_FILE` pointed at a scratch file, then `git write-tree`. The
/// agent's own index is never touched.
pub fn write_wip_tree_within(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    worktree_root: &Path,
    budget: Duration,
) -> String {
    write_wip_tree_by(room_git, git, fs, worktree_root, Instant::now() + budget)
}

/// [`write_wip_tree_within`] under a deadline its caller already owns, so a snapshot spends one
/// budget over its whole sequence rather than one budget per measurement.
///
/// Empty when the tree could not be written, for every reason alike: this feeds a poll whose only
/// recourse is the next tick, and a tick with no tree produces no delta rather than a wrong one.
fn write_wip_tree_by(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    worktree_root: &Path,
    deadline: Instant,
) -> String {
    let git_dir = room_git.stdout(
        git,
        worktree_root,
        &["rev-parse", "--absolute-git-dir"],
        deadline,
    );
    if git_dir.is_empty() {
        warn!("session_room: {worktree_root:?} named no git dir to stage a WIP tree in");
        return String::new();
    }

    // The scratch index lives inside the git directory, and that placement is deliberate twice
    // over. Anywhere under the worktree would stage the index file into the very tree being
    // measured. The system temp directory is usually a different filesystem, which turns the copy
    // below into a byte-for-byte transfer of a file that can be hundreds of megabytes, every tick.
    let scratch = match tempfile::Builder::new()
        .prefix("tddy-wip-index-")
        .tempdir_in(&git_dir)
    {
        Ok(scratch) => scratch,
        Err(e) => {
            warn!("session_room: no scratch index for a WIP tree of {worktree_root:?}: {e}");
            return String::new();
        }
    };
    let scratch_index = scratch.path().join("index");

    // Seeded from the agent's own index rather than started empty, because `git add -A` against an
    // empty index re-hashes every file in the checkout — on a large repository that is minutes of
    // work, repeated at the poll interval. The copy carries git's stat cache, so staging only
    // hashes what actually changed since the agent's last `git` command.
    //
    // A copy, and never the file itself: `git add -A` against the agent's index would rewrite its
    // staging area mid-session, which is the one thing this measurement must never do.
    let agents_index = Path::new(&git_dir).join("index");
    if let Err(e) = seed_scratch_index_on(fs, &agents_index, &scratch_index) {
        warn!(
            "session_room: the index of {worktree_root:?} could not be copied for a WIP tree: {e}"
        );
        return String::new();
    }

    // A torn copy — the agent's git was rewriting its index as this read it — fails the staging
    // below rather than yielding a tree that is half one state and half another.
    let scratch_env = [("GIT_INDEX_FILE", scratch_index.as_os_str())];
    if let Err(reason) = room_git.output(git, worktree_root, &["add", "-A"], &scratch_env, deadline)
    {
        warn!("session_room: staging a WIP tree failed: {reason}");
        return String::new();
    }
    room_git.stdout_with(git, worktree_root, &["write-tree"], &scratch_env, deadline)
}

/// Seed `scratch_index` from the agent's own `index` through the filesystem port.
///
/// [`write_wip_tree_by`] stages against the scratch index, and the copy carries git's stat cache
/// so staging only hashes what changed since the agent's last command. No agent index seeds
/// nothing — staging then starts from an empty index, exactly as before.
///
/// A read-then-write rather than `std::fs::copy`: the scratch file is fresh out of a new temp
/// dir, so there is no mode to carry over, and its lifetime ends with the directory.
pub fn seed_scratch_index_on(
    fs: &dyn tddy_fs_contract::Fs,
    agents_index: &Path,
    scratch_index: &Path,
) -> std::io::Result<()> {
    if !fs.exists(agents_index) {
        return Ok(());
    }
    let bytes = fs.read(agents_index)?;
    fs.write(scratch_index, &bytes)
}

/// The delta one poll tick produces, or `None` when there is nothing to say.
///
/// `None` rather than an empty delta whenever the tick cannot be described, which is never the same
/// as "the tick changed nothing": no previous tree to diff from (the first tick of a room), no
/// current tree (the measurement failed), two identical trees, an unknown `HEAD`, or a diff git
/// could not take. An empty *patch* means "this tick moved nothing" and is a delta a client may be
/// handed; `None` means there is no tick to hand out at all.
///
/// The distinction is the whole safety property. A client that is handed an empty patch records the
/// tick as applied and moves its sequence past it, so an empty patch standing in for a failure is a
/// change the mirror will never learn about and never reconcile.
pub fn tick_delta(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    worktree_root: &Path,
    prev: &WorktreeSnapshot,
    next: &WorktreeSnapshot,
    seq: u64,
) -> Option<ActivityDelta> {
    if prev.wip_tree.is_empty() || next.wip_tree.is_empty() || prev.wip_tree == next.wip_tree {
        return None;
    }
    // A delta whose base is unknown is worse than no delta: the client compares it against its own
    // HEAD, an empty string matches nothing, and every tick would reconcile forever while
    // reporting a mismatch against a commit that was never read rather than saying so.
    if next.head_commit.is_empty() {
        log::warn!(
            "session_room: no delta for seq {seq}: the checkout's HEAD could not be read, so a \
             patch could not name the commit it applies onto"
        );
        return None;
    }
    let patch = match diff_between(
        room_git,
        git,
        worktree_root,
        &prev.wip_tree,
        &next.wip_tree,
        &[],
    ) {
        Ok(patch) => patch,
        Err(reason) => {
            warn!("session_room: no delta for seq {seq}: {reason}");
            return None;
        }
    };
    Some(ActivityDelta {
        seq,
        prev_seq: seq.saturating_sub(1),
        // Where the checkout *ended up*, not where it started. A client applies a delta after it has
        // followed HEAD, so a tick that spanned a commit and named the old commit would be rejected
        // by every client that kept up.
        base_commit: next.head_commit.clone(),
        patch,
        // The whole window, unscoped. The store narrows a tick per call on the way out, and a delta
        // recorded already narrowed could never be sliced into the several calls that share its tick.
        scoped_paths: Vec::new(),
    })
}

/// The ref under which a session's uncommitted state is published, so a client can `git fetch` it.
///
/// Under `refs/tddy/` rather than `refs/heads/` because it is not a branch: it must never appear in
/// `git branch`, never be a push target, and never be something `git checkout` offers by name in
/// the daemon-side repository an agent is working in.
pub fn wip_ref_name(session_id: &str) -> String {
    format!("refs/tddy/session/{session_id}/wip")
}

/// Publish `wip_tree` as a commit parented on `head_commit` and point [`wip_ref_name`] at it.
///
/// This is what makes reconciliation a plain `git fetch` rather than a whole-worktree patch. The
/// mirror is a clone of this repository, so git already knows how to move only the objects it is
/// missing, delta-compressed — where a cumulative patch would re-send the entire dirty tree over a
/// data channel every time a client fell one tick behind.
///
/// Wrapped in a commit rather than published as a bare tree because a tree is not a fetchable tip;
/// the commit costs one object and makes the whole thing an ordinary fetch.
///
/// Returns the commit sha. The ref is deleted when the session's room closes — see
/// [`delete_wip_ref`] — so its objects become unreachable and ordinary `git gc` reclaims them.
pub fn publish_wip_ref(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    worktree_root: &Path,
    session_id: &str,
    head_commit: &str,
    wip_tree: &str,
) -> Result<String, String> {
    let deadline = Instant::now() + DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
    let mut args = vec!["commit-tree", wip_tree];
    // Parentless only when the checkout has no HEAD to parent on: an unborn branch. A HEAD that git
    // did not read never gets here, because that tick is not measured at all (see
    // `LocalCheckout::measure`). A commit-tree given an empty parent fails outright, and a WIP ref
    // that exists is worth more to a client than one that never appears; what it loses is the
    // shortcut of naming its base through the object graph, which the record's `head_commit` (empty
    // for the same reason) already tells it.
    if !head_commit.is_empty() {
        args.push("-p");
        args.push(head_commit);
    }
    let message = format!("tddy session {session_id}: work in progress");
    args.push("-m");
    args.push(&message);

    // Signed by the daemon under a fixed identity rather than by whatever `user.email` the checkout
    // happens to carry: this object is not the agent's work, it is a machine-made snapshot of it,
    // and `git commit-tree` refuses outright in a repository that has configured no identity at all.
    let identity: [(&str, &OsStr); 4] = [
        ("GIT_AUTHOR_NAME", OsStr::new(WIP_COMMIT_IDENTITY_NAME)),
        ("GIT_AUTHOR_EMAIL", OsStr::new(WIP_COMMIT_IDENTITY_EMAIL)),
        ("GIT_COMMITTER_NAME", OsStr::new(WIP_COMMIT_IDENTITY_NAME)),
        ("GIT_COMMITTER_EMAIL", OsStr::new(WIP_COMMIT_IDENTITY_EMAIL)),
    ];
    let commit = room_git.output(git, worktree_root, &args, &identity, deadline)?;
    let commit = String::from_utf8_lossy(&commit).trim().to_string();
    if commit.is_empty() {
        return Err(format!(
            "git commit-tree in {worktree_root:?} named no commit for tree {wip_tree}"
        ));
    }

    room_git.output(
        git,
        worktree_root,
        &["update-ref", &wip_ref_name(session_id), &commit],
        &[],
        deadline,
    )?;
    Ok(commit)
}

/// Who the WIP commits of every session are made by. Not a person and never presented as one: an
/// address in the reserved `.invalid` TLD cannot be mailed, so no one can mistake a snapshot for
/// work someone signed.
const WIP_COMMIT_IDENTITY_NAME: &str = "tddy-daemon";
const WIP_COMMIT_IDENTITY_EMAIL: &str = "tddy-daemon@tddy.invalid";

/// Drop a session's WIP ref, leaving its objects unreachable.
///
/// Called on the same path that closes the room. Without it a deleted session's uncommitted state
/// would be pinned in the project repository forever, which is a leak measured in whole worktrees.
/// A ref that was never published deletes without complaint — `git update-ref -d` treats an absent
/// ref as already gone — so closing a room that never got as far as publishing one is not an error.
pub fn delete_wip_ref(
    room_git: &dyn RoomGit,
    git: &GitProgram,
    worktree_root: &Path,
    session_id: &str,
) -> Result<(), String> {
    let deadline = Instant::now() + DEFAULT_SESSION_ROOM_GIT_TIMEOUT;
    room_git.output(
        git,
        worktree_root,
        &["update-ref", "-d", &wip_ref_name(session_id)],
        &[],
        deadline,
    )?;
    Ok(())
}
