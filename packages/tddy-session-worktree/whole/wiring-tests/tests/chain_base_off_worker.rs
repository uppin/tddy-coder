//! A PR-stack node's base is resolved without holding an async worker while its fetch waits
//! (`#deaf-peer` 1/5).
//!
//! The parent is a pr-stack orchestrator whose node's base resolution fetches `origin`; `origin` is
//! served by a `remote.origin.uploadpack` script that never answers until the test releases it, so
//! the fetch waits out the remote-git bound. The test runs on a single-threaded runtime: if the
//! resolution blocked that thread, nothing else could run until it returned.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use tddy_workspace_bins::git_stub::git_program;

use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::changeset::{WorkItem, WorkQueue};
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_fixtures::work_queue_fixtures::write_changeset_with_stack;
use tddy_session_worktree::api::session_worktree_git::SpawnedBranch;
use tddy_session_worktree::resolve_chain_base_ref_off_worker;

const THE_BOUND: Duration = Duration::from_secs(2);
const AN_UNBOUNDED_FETCH: Duration = Duration::from_secs(30);
const ORCHESTRATOR: &str = "orchestrator-1";
const CHILD_BRANCH: &str = "feature/stack/child";

fn git(dir: &Path, args: &[&str]) {
    let out = tddy_workspace_bins::git_stub::command()
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A project checkout whose `origin` never answers a fetch, under a sessions tree whose
/// orchestrator plans a child node on a materialized parent.
struct AStackWhoseOriginNeverAnswers {
    scratch: PathBuf,
    repo: PathBuf,
    sessions_base: PathBuf,
    release: PathBuf,
}

impl AStackWhoseOriginNeverAnswers {
    fn new() -> Self {
        let scratch =
            std::env::temp_dir().join(format!("tddy-chain-base-off-worker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        let origin = scratch.join("origin.git");
        let repo = scratch.join("repo");
        fs::create_dir_all(&origin).unwrap();
        fs::create_dir_all(&repo).unwrap();
        git(&origin, &["init", "--bare", "-q", "-b", "master"]);
        git(&repo, &["init", "-q", "-b", "master"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "T"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(
            &repo,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(&repo, &["push", "-q", "-u", "origin", "master"]);
        git(
            &repo,
            &["push", "-q", "origin", "master:feature/stack/parent"],
        );

        let release = scratch.join("release");
        let made = Command::new("mkfifo").arg(&release).status().unwrap();
        assert!(made.success(), "mkfifo");
        let script = scratch.join("upload-pack");
        fs::write(
            &script,
            format!("#!/bin/sh\nread _ < '{}'\n", release.display()),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        git(
            &repo,
            &[
                "config",
                "remote.origin.uploadpack",
                script.to_str().unwrap(),
            ],
        );

        let sessions_base = scratch.join("sessions");
        write_changeset_with_stack(
            tddy_fs_testing::disk_fs(),
            &unified_session_dir_path(&sessions_base, ORCHESTRATOR),
            Changeset {
                recipe: Some("pr-stack".to_string()),
                ..Changeset::default()
            },
            Some(WorkQueue {
                version: 1,
                nodes: vec![
                    WorkItem {
                        node_id: "bottom".to_string(),
                        title: "bottom".to_string(),
                        branch_suggestion: Some("feature/stack/parent".to_string()),
                        branch: Some("feature/stack/parent".to_string()),
                        ..Default::default()
                    },
                    WorkItem {
                        node_id: "child".to_string(),
                        title: "child".to_string(),
                        branch_suggestion: Some(CHILD_BRANCH.to_string()),
                        parents: vec!["bottom".to_string()],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
        );
        Self {
            scratch,
            repo,
            sessions_base,
            release,
        }
    }
}

impl Drop for AStackWhoseOriginNeverAnswers {
    fn drop(&mut self) {
        // Release an upload-pack still blocked on the FIFO, then remove the tree. Opened read-write
        // so the open never waits for a reader that already left.
        let _ = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.release);
        let _ = fs::remove_dir_all(&self.scratch);
    }
}

#[tokio::test]
async fn resolving_a_chain_base_off_the_worker_leaves_the_runtime_free_while_its_fetch_waits() {
    // Given a stack child whose base resolution fetches an origin that never answers
    tddy_git::set_git_network_timeout(THE_BOUND);
    let stack = AStackWhoseOriginNeverAnswers::new();

    // When it is resolved while another task on this single-threaded runtime wants to run
    let resolving = async {
        let resolved = resolve_chain_base_ref_off_worker(
            git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            tddy_fs_testing::disk_fs(),
            stack.sessions_base.clone(),
            Some(ORCHESTRATOR.to_string()),
            SpawnedBranch {
                repo_root: &stack.repo,
                work_item_id: "",
                new_branch_name: CHILD_BRANCH,
            },
        )
        .await;
        (resolved, Instant::now())
    };
    let other_work = async {
        tokio::task::yield_now().await;
        Instant::now()
    };
    let ((resolved, resolved_at), other_ran_at) = tokio::time::timeout(AN_UNBOUNDED_FETCH, async {
        tokio::join!(resolving, other_work)
    })
    .await
    .expect("the resolution is still running: its fetch was not bounded");

    // Then the other task ran while the fetch waited, and the resolution failed at the bound
    assert!(
        other_ran_at < resolved_at,
        "the runtime's only worker was held by the fetch"
    );
    let refusal = resolved.expect_err("a base whose remote never answers cannot resolve");
    assert!(
        refusal.contains("no answer within 2 s"),
        "the refusal names the bound: {refusal}"
    );
}
