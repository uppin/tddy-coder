//! What `GitHostWorktrees` asks a target's shell when a close reads a worktree and removes it,
//! through a scripted shell: the reads of what would be lost, and the forced removal with its prune.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_remote_shell::{
    ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell, RemoteShellError,
    ShellAddress, StreamedExec,
};
use tddy_worktree_service::host_worktrees::GitHostWorktrees;
use tddy_worktree_service_api::api::host_worktrees::{TargetWorktreeRemoval, WorktreeLossReads};

const REPO: &str = "/home/dev/repo";
const WORKTREE: &str = "/home/dev/repo/.worktrees/wt-1";

type Responder = Box<dyn Fn(&str) -> ExecOutput + Send + Sync>;

struct ScriptedShell {
    commands: Mutex<Vec<String>>,
    responder: Responder,
}

impl ScriptedShell {
    fn new<F>(f: F) -> Self
    where
        F: Fn(&str) -> ExecOutput + Send + Sync + 'static,
    {
        Self {
            commands: Mutex::new(Vec::new()),
            responder: Box::new(f),
        }
    }

    fn commands(&self) -> String {
        self.commands.lock().unwrap().join("\n")
    }
}

#[async_trait]
impl RemoteShell for ScriptedShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("os-user", "testuser")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.commands.lock().unwrap().push(request.command.clone());
        Ok((self.responder)(&request.command))
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, _command: &str) -> InteractiveCommand {
        InteractiveCommand {
            argv: Vec::new(),
            env: Vec::new(),
            exit: InteractiveExit::ClientStatus,
        }
    }
}

#[tokio::test]
async fn a_target_loss_read_reports_the_dirty_file_and_the_unpushed_commit() {
    // Given a target worktree with one modified file and one unpushed commit
    let shell = ScriptedShell::new(|cmd| {
        if cmd.contains("--porcelain") {
            ExecOutput::succeeded(b" M src/lib.rs\0".to_vec())
        } else if cmd.contains("--count") {
            ExecOutput::succeeded(b"1\n".to_vec())
        } else if cmd.contains("%H%x1f%s") {
            ExecOutput::succeeded(b"abc1234\x1fAdd feature\n".to_vec())
        } else {
            ExecOutput::succeeded(Vec::new())
        }
    });

    // When what removing it would lose is read
    let loss = GitHostWorktrees
        .read_target_worktree_loss(&shell, WORKTREE, Some("origin/master"))
        .await
        .expect("the loss is read");

    // Then the dirty file and the unpushed commit come back from the shell
    assert_eq!(loss.dirty_files.len(), 1);
    assert_eq!(loss.dirty_files[0].path, "src/lib.rs");
    assert_eq!(loss.unpushed_count, 1);
    assert_eq!(loss.unpushed.len(), 1);
    assert_eq!(loss.unpushed[0].subject, "Add feature");
    let commands = shell.commands();
    assert!(
        commands.contains("--porcelain"),
        "the reads must run through the shell:\n{commands}"
    );
}

#[tokio::test]
async fn a_forced_target_removal_removes_and_prunes_through_the_shell() {
    // Given a worktree that disappears once git worktree remove --force runs
    let removed = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&removed);
    let shell = ScriptedShell::new(move |cmd| {
        if cmd.contains("worktree remove --force") {
            seen.store(true, Ordering::SeqCst);
        }
        if cmd.contains("echo present") {
            if seen.load(Ordering::SeqCst) {
                ExecOutput::succeeded(b"absent\n".to_vec())
            } else {
                ExecOutput::succeeded(b"present\n".to_vec())
            }
        } else {
            ExecOutput::succeeded(Vec::new())
        }
    });

    // When it is removed
    GitHostWorktrees
        .force_remove_worktree_via_shell(&shell, REPO, WORKTREE)
        .await
        .expect("the removal through the shell succeeds");

    // Then git remove and prune ran via the shell
    let commands = shell.commands();
    assert!(
        commands.contains(
            "git -C '/home/dev/repo' worktree remove --force '/home/dev/repo/.worktrees/wt-1'"
        ) && commands.contains("git -C '/home/dev/repo' worktree prune"),
        "git remove and prune must run through the shell:\n{commands}"
    );
}
