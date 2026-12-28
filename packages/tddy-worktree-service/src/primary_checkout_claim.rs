//! The primary-checkout claim: one live agent session at a time works in a project's primary
//! checkout (`main_repo_path`).
//!
//! A project's primary checkout is the one directory every branch worktree is cut from and every
//! session's start reads, so two agents committing in it at once interleave more than their
//! branches: they interleave the checkouts themselves. The rule is judged where the worktrees live
//! (this crate), over sessions that are someone else's — so, as [`crate::branch_owner`] does, the
//! session listing arrives through a port and what crosses it is [`SessionClaim`], the fields the
//! rule reads rather than everything a session is.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Daemon — the primary-checkout
//! claim.

use std::path::{Path, PathBuf};

use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_rpc::Status;

/// One session's claim on a directory, reduced to what the primary-checkout rule reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionClaim {
    pub session_id: String,
    /// The name the session was given (its `display_name`); empty when it has none.
    pub name: String,
    /// The directory the session runs in, as its record names it.
    pub repo_path: Option<PathBuf>,
    /// Whether this is a `workspace` session: one that neither takes nor is refused by the claim.
    /// A shell in the checkout is not an agent committing to it, and the daemon did not create the
    /// directory for it, so it holds nothing and is held back by nothing.
    pub is_workspace: bool,
}

/// What sessions exist, reduced to what the primary-checkout rule reads.
///
/// The one thing this crate cannot answer for itself — implemented by the caller over its own
/// session reader, as [`crate::branch_owner::SessionListing`] is.
pub trait SessionListing: Send + Sync {
    /// Every session recorded under the sessions base the implementer serves, in any order.
    ///
    /// A session whose record cannot be read is omitted rather than reported as an error, as
    /// [`crate::branch_owner::SessionListing`] does: it claims no directory, so it can hold none,
    /// and failing the whole scan over one unreadable record would turn a stale file into a
    /// refusal to start any session at all.
    fn sessions(&self) -> anyhow::Result<Vec<SessionClaim>>;
}

/// The live session holding the primary checkout at `path`, or `None` when nothing holds it.
///
/// `path` is canonical: the caller canonicalized the checkout the start would work in, and each
/// candidate session's recorded `repo_path` is canonicalized here before it is compared — a
/// session started through a path with a symlink in it holds the same directory a canonical
/// spelling of it does.
///
/// A session holds the checkout when it works in exactly that directory, is not a `workspace`
/// session, and is live in `live_sessions`. A stopped holder holds nothing: its checkout is free
/// until it runs again. When several sessions match, the first live one is reported — one holder
/// is enough to refuse a second, and which of them is named does not change the answer.
///
/// `fs` is the filesystem port this crate reaches disk through: both sides of the comparison are
/// canonicalized through it.
pub fn primary_checkout_holder(
    fs: &dyn tddy_fs_contract::Fs,
    projects: &[tddy_projects::project_storage::ProjectData],
    live_sessions: &LiveSessions,
    listing: &dyn SessionListing,
    path: &Path,
) -> Option<SessionClaim> {
    let is_a_primary_checkout = projects.iter().any(|project| {
        fs.canonicalize(Path::new(&project.main_repo_path))
            .ok()
            .is_some_and(|primary| primary == path)
    });
    if !is_a_primary_checkout {
        return None;
    }
    listing.sessions().ok()?.into_iter().find(|session| {
        !session.is_workspace
            && live_sessions.contains(&session.session_id)
            && session
                .repo_path
                .as_ref()
                .and_then(|repo_path| fs.canonicalize(repo_path).ok())
                .is_some_and(|recorded| recorded == path)
    })
}

/// The refusal a start that would work in a held primary checkout is answered with: which
/// checkout, and which live session holds it.
pub fn refusal(path: &Path, holder: &SessionClaim) -> Status {
    Status::failed_precondition(format!(
        "the project's primary checkout {} is held by session {} ({})",
        path.display(),
        holder.session_id,
        if holder.name.is_empty() {
            "unnamed"
        } else {
            &holder.name
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn a_project_at(path: &Path) -> tddy_projects::project_storage::ProjectData {
        tddy_projects::project_storage::ProjectData {
            project_id: "proj-1".to_string(),
            name: "proj-1".to_string(),
            git_url: String::new(),
            main_repo_path: path.to_string_lossy().into_owned(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: std::collections::HashMap::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }
    }

    struct TheSessions(Vec<SessionClaim>);

    impl SessionListing for TheSessions {
        fn sessions(&self) -> anyhow::Result<Vec<SessionClaim>> {
            Ok(self.0.clone())
        }
    }

    fn a_claim(session_id: &str, repo_path: &Path) -> SessionClaim {
        SessionClaim {
            session_id: session_id.to_string(),
            name: String::new(),
            repo_path: Some(repo_path.to_path_buf()),
            is_workspace: false,
        }
    }

    fn a_workspace_at(repo_path: &Path) -> SessionClaim {
        SessionClaim {
            session_id: "the-shell".to_string(),
            name: String::new(),
            repo_path: Some(repo_path.to_path_buf()),
            is_workspace: true,
        }
    }

    #[test]
    fn a_live_agent_session_in_the_primary_checkout_holds_it() {
        // Given a project registered at `dir`, and a live session recorded in it
        let dir = tempfile::tempdir().unwrap();
        let projects = vec![a_project_at(dir.path())];
        let sessions = TheSessions(vec![a_claim("the-holder", dir.path())]);

        // When the holder is asked about the checkout's canonical spelling (macOS's temp
        // directory is reached through the `/var` symlink, so `dir.path()` is not canonical)
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::of(["the-holder"]),
            &sessions,
            &dir.path().canonicalize().unwrap(),
        );

        // Then
        assert_eq!(
            holder.map(|holder| holder.session_id),
            Some("the-holder".to_string())
        );
    }

    #[test]
    fn a_directory_no_project_registers_is_held_by_nobody() {
        // Given a project registered elsewhere
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let projects = vec![a_project_at(elsewhere.path())];
        let sessions = TheSessions(vec![a_claim("the-holder", dir.path())]);

        // When
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::of(["the-holder"]),
            &sessions,
            dir.path(),
        );

        // Then
        assert_eq!(holder, None);
    }

    #[test]
    fn a_stopped_holder_holds_nothing() {
        // Given the only session in the primary checkout is not live
        let dir = tempfile::tempdir().unwrap();
        let projects = vec![a_project_at(dir.path())];
        let sessions = TheSessions(vec![a_claim("stopped-holder", dir.path())]);

        // When
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::none(),
            &sessions,
            dir.path(),
        );

        // Then
        assert_eq!(holder, None);
    }

    #[test]
    fn a_workspace_session_in_the_primary_checkout_neither_takes_nor_is_refused_by_the_claim() {
        // Given a live workspace session in the primary checkout
        let dir = tempfile::tempdir().unwrap();
        let projects = vec![a_project_at(dir.path())];
        let sessions = TheSessions(vec![a_workspace_at(dir.path())]);

        // When
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::of(["the-shell"]),
            &sessions,
            dir.path(),
        );

        // Then
        assert_eq!(holder, None);
    }

    #[test]
    fn a_session_in_another_directory_of_the_same_project_holds_nothing() {
        // Given a live agent session on a worktree cut beside the primary checkout
        let dir = tempfile::tempdir().unwrap();
        let projects = vec![a_project_at(dir.path())];
        let worktree = dir.path().join(".worktrees/other");
        fs::create_dir_all(&worktree).unwrap();
        let sessions = TheSessions(vec![a_claim("on-its-own-worktree", &worktree)]);

        // When
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::of(["on-its-own-worktree"]),
            &sessions,
            dir.path(),
        );

        // Then
        assert_eq!(holder, None);
    }

    #[test]
    fn a_symlinked_spelling_of_the_primary_checkout_is_the_same_claim() {
        // Given a project registered at `dir`, reached through a symlink, and a live session
        // recorded through the symlink too
        let dir = tempfile::tempdir().unwrap();
        let link_dir = tempfile::tempdir().unwrap();
        let link = link_dir.path().join("to-the-checkout");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        let projects = vec![a_project_at(dir.path())];
        let sessions = TheSessions(vec![a_claim("the-holder", &link)]);

        // When the holder is asked about the checkout's canonical spelling
        let holder = primary_checkout_holder(
            &tddy_fs_testing::DiskFs,
            &projects,
            &LiveSessions::of(["the-holder"]),
            &sessions,
            &dir.path().canonicalize().unwrap(),
        );

        // Then
        assert_eq!(
            holder.map(|holder| holder.session_id),
            Some("the-holder".to_string())
        );
    }

    #[test]
    fn the_refusal_names_the_checkout_and_its_holder() {
        // Given a holder with a name
        let dir = tempfile::tempdir().unwrap();
        let holder = SessionClaim {
            session_id: "the-holder".to_string(),
            name: "the fix".to_string(),
            repo_path: Some(dir.path().to_path_buf()),
            is_workspace: false,
        };

        // When
        let status = refusal(dir.path(), &holder);

        // Then
        assert_eq!(
            (
                status.code(),
                status.message().contains(&format!(
                    "the project's primary checkout {} is held by session the-holder (the fix)",
                    dir.path().display()
                ))
            ),
            (tddy_rpc::Code::FailedPrecondition, true),
            "{}",
            status.message()
        );
    }

    #[test]
    fn the_refusal_of_an_unnamed_session_says_so() {
        // Given a holder with no name
        let dir = tempfile::tempdir().unwrap();
        let holder = a_claim("the-holder", dir.path());

        // When
        let status = refusal(dir.path(), &holder);

        // Then
        assert!(
            status
                .message()
                .contains("held by session the-holder (unnamed)"),
            "{}",
            status.message()
        );
    }
}
