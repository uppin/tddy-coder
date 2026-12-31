//! Git on a project-home session's target worktree (`#project-home` 7/7).
//!
//! The values and the activity gate are `tddy_worktree_service_rules::session_git_ops`; this module
//! runs the operations.
//!
//! The target comes from `session_target::resolve_session_target` (node 5) and carries its
//! activity.
//!
//! PRD: docs/ft/daemon/project-concept.md § Git tools.

use tddy_git_exec_contract::GitProgram;
use tddy_worktree_service_rules::session_git_ops::{
    requires_inactive_target, GitOp, GitOpError, GitOpOutcome, PushIdentity, ResetMode,
};
use tddy_worktree_service_rules::session_target::SessionTarget;

mod run;

/// Run `op` on `target`, applying the activity gate first.
///
/// The gate is checked before any git process starts, so a refused operation changes nothing.
pub(crate) fn run_git_op(
    git: &GitProgram,
    target: &SessionTarget,
    op: GitOp,
    push_identity: &PushIdentity,
) -> Result<GitOpOutcome, GitOpError> {
    if target.is_active && requires_inactive_target(&op) {
        return Err(GitOpError::TargetActive {
            session_id: target.session_id.clone(),
        });
    }
    let worktree = target.worktree().map_err(GitOpError::NoWorktree)?;
    run::run(git, worktree, push_identity, op)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── push remote (`#orchestrators` 10/11) ──────────────────────────────────────────────────

    fn git_in(dir: &std::path::Path, args: &[&str]) -> String {
        let out = tddy_workspace_bins::git_stub::git_program()
            .command()
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "t@t.com")
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(
            out.status.success(),
            "git {args:?} in {dir:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A session worktree on `feature` whose only remote is a bare repository named `upstream`.
    /// Answers the temp dir, the worktree and the bare remote.
    fn a_worktree_whose_only_remote_is_upstream(
    ) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let bare = tmp.path().join("upstream.git");
        let worktree = tmp.path().join("work");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&worktree).unwrap();
        git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
        git_in(&worktree, &["init", "-q", "-b", "feature"]);
        git_in(&worktree, &["commit", "-q", "--allow-empty", "-m", "work"]);
        git_in(
            &worktree,
            &["remote", "add", "upstream", bare.to_str().unwrap()],
        );
        (tmp, worktree, bare)
    }

    fn a_target_at(worktree: &std::path::Path) -> SessionTarget {
        SessionTarget {
            session_id: "child-1".to_string(),
            project_id: "proj".to_string(),
            worktree: Some(worktree.to_path_buf()),
            branch: "feature".to_string(),
            base_ref: "upstream/main".to_string(),
            is_active: false,
            codebase: None,
        }
    }

    #[test]
    fn a_push_goes_to_the_remote_its_identity_names() {
        // Given a worktree whose only remote is `upstream`, and an identity naming it
        let (_tmp, worktree, bare) = a_worktree_whose_only_remote_is_upstream();
        let identity = PushIdentity {
            remote_name: Some("upstream".to_string()),
            ..PushIdentity::default()
        };

        // When its branch is pushed
        let pushed = run_git_op(
            &tddy_workspace_bins::git_stub::git_program(),
            &a_target_at(&worktree),
            GitOp::Push {
                force_with_lease: false,
            },
            &identity,
        );

        // Then the push lands on `upstream`
        assert!(pushed.is_ok(), "{pushed:?}");
        assert_eq!(
            git_in(&bare, &["rev-parse", "refs/heads/feature"]),
            git_in(&worktree, &["rev-parse", "HEAD"])
        );
    }

    #[test]
    fn a_push_with_an_account_token_wires_its_credential_helper_and_token_env() {
        let token = "gho_push_credential_test";
        let (cfg_args, cfg_env) = run::push_credential_wiring(token);
        assert_eq!(cfg_args[0], "-c");
        assert!(cfg_args[1].starts_with("credential.helper=!"));
        assert!(!cfg_args[1].contains(token), "token must never be in argv");
        assert!(cfg_env.contains(&(run::PUSH_TOKEN_ENV, token.to_string())));
        assert!(cfg_env.contains(&("GIT_CONFIG_COUNT", "1".to_string())));
        assert!(cfg_env.contains(&("GIT_CONFIG_KEY_0", "credential.helper".to_string())));
        assert!(cfg_env.contains(&("GIT_CONFIG_VALUE_0", run::CREDENTIAL_HELPER.to_string())));

        // And executing the credential helper script with the token env yields git's credential
        // lines with the exact token.
        let helper_script = run::CREDENTIAL_HELPER
            .strip_prefix('!')
            .expect("shell helper starts with !");
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", helper_script])
            .env(run::PUSH_TOKEN_ENV, token)
            .output()
            .expect("sh runs credential helper");
        assert!(out.status.success(), "{:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("username=x-access-token\n"), "{stdout}");
        assert!(stdout.contains(&format!("password={token}\n")), "{stdout}");
    }

    #[test]
    fn a_push_with_an_account_token_lands_on_the_configured_remote() {
        let (_tmp, worktree, bare) = a_worktree_whose_only_remote_is_upstream();
        let identity = PushIdentity {
            remote_name: Some("upstream".to_string()),
            account_token: Some("gho_secret".to_string()),
            ..PushIdentity::default()
        };

        let pushed = run_git_op(
            &tddy_workspace_bins::git_stub::git_program(),
            &a_target_at(&worktree),
            GitOp::Push {
                force_with_lease: false,
            },
            &identity,
        );

        assert!(pushed.is_ok(), "{pushed:?}");
        assert_eq!(
            git_in(&bare, &["rev-parse", "refs/heads/feature"]),
            git_in(&worktree, &["rev-parse", "HEAD"])
        );
    }
}
