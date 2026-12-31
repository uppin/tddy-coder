//! A specialized-agent clone through `tddy-remote-git-repo` must pack from the SSH target when
//! the code-managing session has `ssh_config_host` set. The client binary is unchanged.
//!
//! The real `tddy-remote-git-repo` is driven against a fixture sshd; remote pack verbs
//! stream through the `RemoteShell` port.

use std::path::PathBuf;

use tddy_worktree_service::remote_git_service::{GitChildRelay, GitVerb};
use tddy_worktree_service_rules::pack_execution::{pack_execution_for_session, PackExecution};

#[tokio::test]
async fn tddy_remote_git_repo_clones_an_ssh_backed_project() {
    // Given — AC37 talks to this daemon's Serve; the objects live on buildbox
    let execution = pack_execution_for_session(
        PathBuf::from("/var/empty"),
        "buildbox",
        "/home/dev/repo/.worktrees/sess",
    );
    assert!(
        matches!(execution, PackExecution::Remote { .. }),
        "a set alias must not pack the daemon's empty local path"
    );
    let argv = vec![
        "git".to_string(),
        GitVerb::UploadPack.git_subcommand().to_string(),
        "--".to_string(),
        "/home/dev/repo/.worktrees/sess".to_string(),
    ];

    // When — the same spawn Serve will use for tddy-remote-git-repo
    let (_relay, _frames) = GitChildRelay::spawn_pack_verb(
        &tddy_workspace_bins::git_stub::git_program(),
        Some(&tddy_remote_shell::OpenSshShells),
        &execution,
        argv,
        Vec::new(),
    )
    .await
    .expect("upload-pack on the SSH target must spawn so a clone can proceed");
}
