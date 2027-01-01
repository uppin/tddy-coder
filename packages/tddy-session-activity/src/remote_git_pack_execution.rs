//! Resolve [`PackExecution`] for `RemoteGitService.Serve` from session metadata n2 persists.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_projects_api::api::ProjectStore;
use tddy_worktree_service_api::api::remote_git::{
    PackExecutionResolver, ProjectsDirResolver, SessionsBaseResolver,
};
use tddy_worktree_service_rules::pack_execution::{pack_execution_for_session, PackExecution};

use crate::session_reader::list_sessions_in_dir_on;
use tddy_session_activity_api::api::session_records::SessionEntry;

/// Production resolver: when a project has an SSH-backed session, pack verbs run on that target.
pub fn pack_execution_resolver_from_sessions(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    projects: Arc<dyn ProjectStore>,
    sessions_base_resolver: SessionsBaseResolver,
    projects_dir_resolver: ProjectsDirResolver,
) -> PackExecutionResolver {
    Arc::new(move |ctx| {
        resolve_pack_execution(
            PackSources {
                fs: &*fs,
                projects: &*projects,
                sessions_base_resolver: &sessions_base_resolver,
                projects_dir_resolver: &projects_dir_resolver,
            },
            &ctx.os_user,
            &ctx.project_ref,
            ctx.local_repo_path,
            &ctx.live_sessions,
        )
    })
}

/// Where a pack execution is looked up: the filesystem, the registry and each user's directories.
struct PackSources<'a> {
    fs: &'a dyn tddy_fs_contract::Fs,
    projects: &'a dyn ProjectStore,
    sessions_base_resolver: &'a SessionsBaseResolver,
    projects_dir_resolver: &'a ProjectsDirResolver,
}

fn resolve_pack_execution(
    sources: PackSources<'_>,
    os_user: &str,
    project_ref: &str,
    local_repo_path: PathBuf,
    live: &LiveSessions,
) -> PackExecution {
    let PackSources {
        fs,
        projects,
        sessions_base_resolver,
        projects_dir_resolver,
    } = sources;
    let Some(sessions_base) = sessions_base_resolver(os_user) else {
        return pack_execution_for_session(local_repo_path, "", "");
    };
    let Some(projects_dir) = projects_dir_resolver(os_user) else {
        return pack_execution_for_session(local_repo_path, "", "");
    };
    let project = match projects.find_project_by_ref(&projects_dir, project_ref) {
        Ok(Some(p)) => p,
        _ => return pack_execution_for_session(local_repo_path, "", ""),
    };
    let sessions = list_sessions_in_dir_on(fs, &sessions_base, live).unwrap_or_default();
    let Some(session) = best_ssh_session_for_project(&sessions, &project.project_id) else {
        return pack_execution_for_session(local_repo_path, "", "");
    };
    // A record without a path is a record this daemon did not write: it names no checkout on
    // the target, so the pack runs locally rather than against a guessed path.
    let Some(remote_repo_path) = remote_repo_path_for_session(session) else {
        return pack_execution_for_session(local_repo_path, "", "");
    };
    pack_execution_for_session(local_repo_path, &session.ssh_config_host, &remote_repo_path)
}

fn best_ssh_session_for_project<'a>(
    sessions: &'a [SessionEntry],
    project_id: &str,
) -> Option<&'a SessionEntry> {
    let mut ssh_sessions: Vec<&SessionEntry> = sessions
        .iter()
        .filter(|s| s.project_id == project_id && !s.ssh_config_host.trim().is_empty())
        .collect();
    if ssh_sessions.is_empty() {
        return None;
    }
    ssh_sessions.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
    ssh_sessions.first().copied()
}

/// The worktree path `session` recorded, when it recorded one. A session whose record names
/// no path is treated as not SSH-backed: no path is guessed for it.
fn remote_repo_path_for_session(session: &SessionEntry) -> Option<String> {
    let trimmed = session.repo_path.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use std::path::Path;

    use tddy_changeset_api::api::session_metadata::{write_session_metadata_on, SessionMetadata};
    use tddy_projects_api::api::ProjectData;
    use tddy_worktree_service_api::api::remote_git::PackExecutionContext;

    use super::*;

    /// The one registry these tests resolve against, held in memory.
    struct OneRegistry {
        projects_dir: PathBuf,
        rows: Vec<ProjectData>,
    }

    impl OneRegistry {
        fn of(projects_dir: &Path, rows: Vec<ProjectData>) -> Self {
            Self {
                projects_dir: projects_dir.to_path_buf(),
                rows,
            }
        }
    }

    impl ProjectStore for OneRegistry {
        fn find_project(
            &self,
            _projects_dir: &Path,
            _project_id: &str,
        ) -> anyhow::Result<Option<ProjectData>> {
            unimplemented!("pack execution resolves by ref")
        }

        fn find_project_by_ref(
            &self,
            projects_dir: &Path,
            project_ref: &str,
        ) -> anyhow::Result<Option<ProjectData>> {
            let rows = self.read_projects(projects_dir)?;
            Ok(rows
                .into_iter()
                .find(|p| p.project_id == project_ref || p.name == project_ref))
        }

        fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
            assert_eq!(projects_dir, self.projects_dir);
            Ok(self.rows.clone())
        }

        fn main_repo_path_for_host(
            &self,
            _projects_dir: &Path,
            _project_id: &str,
            _host_key: &str,
        ) -> anyhow::Result<Option<String>> {
            unimplemented!("pack execution reads no per-host path")
        }

        fn effective_remote_name_for_project(
            &self,
            _git: &tddy_projects_api::api::GitProgram,
            _plumbing: &dyn tddy_git_api::api::GitPlumbing,
            _projects_dir: &Path,
            _project_id: &str,
            _repo_root: &Path,
        ) -> anyhow::Result<String> {
            unimplemented!("pack execution runs no git")
        }
    }

    fn write_session(
        sessions_base: &Path,
        session_id: &str,
        project_id: &str,
        ssh_host: &str,
        repo_path: &str,
        updated_at: &str,
    ) {
        let session_dir = sessions_base.join("sessions").join(session_id);
        std::fs::create_dir_all(&session_dir).expect("session dir");
        write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            &SessionMetadata {
                owner_subject: None,
                display_name: None,
                effort: None,
                session_id: session_id.to_string(),
                project_id: project_id.to_string(),
                created_at: "2026-01-01T00:00:00Z".to_string(),
                updated_at: updated_at.to_string(),
                status: "running".to_string(),
                repo_path: Some(repo_path.to_string()),
                pid: None,
                tool: None,
                livekit_room: None,
                pending_elicitation: false,
                previous_session_id: None,
                session_type: None,
                model: None,
                cursor_chat_id: None,
                harness_resume_token: None,
                activity_status: None,
                hook_token: None,
                sandbox: None,
                agent: None,
                recipe: None,
                agents: Vec::new(),
                agents_rev: 0,
                legacy_specialized_agents: Vec::new(),
                codebase_daemon_instance_id: None,
                codebase_session_id: None,
                agent_daemon_instance_id: None,
                agent_session_id: None,
                ssh_config_host: Some(ssh_host.to_string()),
                target: None,
                managed_codebase: false,
                session_role: None,
                tmux_session: None,
                orchestration_mark: None,
                agent_conversations: Vec::new(),
            },
        )
        .expect("write session metadata");
    }

    #[test]
    fn resolver_without_ssh_sessions_packs_locally() {
        // Given
        let home = tempfile::tempdir().expect("tempdir");
        let sessions_base = home.path().join(".tddy");
        let projects_dir = sessions_base.join("projects");
        let local_repo = home.path().join("repos").join("app");
        std::fs::create_dir_all(&local_repo).expect("repo");
        let registry = OneRegistry::of(
            &projects_dir,
            vec![ProjectData {
                project_id: "proj-1".to_string(),
                name: "my-app".to_string(),
                git_url: "https://github.com/example/my-app.git".to_string(),
                main_repo_path: local_repo.to_string_lossy().to_string(),
                main_branch_ref: None,
                remote_name: None,
                host_repo_paths: HashMap::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: None,
                orchestrator_defaults: None,
                lifecycle: Default::default(),
            }],
        );

        let sessions_base_owned = sessions_base.clone();
        let projects_dir_owned = projects_dir.clone();
        let sessions_base_resolver: SessionsBaseResolver =
            Arc::new(move |_| Some(sessions_base_owned.clone()));
        let projects_dir_resolver: ProjectsDirResolver =
            Arc::new(move |_| Some(projects_dir_owned.clone()));
        let resolver = pack_execution_resolver_from_sessions(
            tddy_fs_testing::disk_fs(),
            Arc::new(registry),
            sessions_base_resolver,
            projects_dir_resolver,
        );

        // When
        let execution = resolver(PackExecutionContext {
            os_user: "dev".to_string(),
            project_ref: "my-app".to_string(),
            local_repo_path: local_repo.clone(),
            live_sessions: LiveSessions::none(),
        });

        // Then
        assert_eq!(
            execution,
            PackExecution::Local {
                repo_path: local_repo
            }
        );
    }

    #[test]
    fn resolver_picks_an_ssh_backed_session_for_the_project() {
        // Given
        let home = tempfile::tempdir().expect("tempdir");
        let sessions_base = home.path().join(".tddy");
        let projects_dir = sessions_base.join("projects");
        let local_repo = home.path().join("repos").join("app");
        std::fs::create_dir_all(&local_repo).expect("repo");
        let registry = OneRegistry::of(
            &projects_dir,
            vec![ProjectData {
                project_id: "proj-1".to_string(),
                name: "my-app".to_string(),
                git_url: "https://github.com/example/my-app.git".to_string(),
                main_repo_path: local_repo.to_string_lossy().to_string(),
                main_branch_ref: None,
                remote_name: None,
                host_repo_paths: HashMap::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: None,
                orchestrator_defaults: None,
                lifecycle: Default::default(),
            }],
        );
        write_session(
            &sessions_base,
            "sess-a",
            "proj-1",
            "buildbox",
            "/home/coder/.tddy/repos/my-app/.worktrees/sess-a",
            "2026-01-02T00:00:00Z",
        );
        write_session(
            &sessions_base,
            "sess-b",
            "proj-1",
            "buildbox",
            "/home/coder/.tddy/repos/my-app/.worktrees/sess-b",
            "2026-01-03T00:00:00Z",
        );

        let sessions_base_owned = sessions_base.clone();
        let projects_dir_owned = projects_dir.clone();
        let sessions_base_resolver: SessionsBaseResolver =
            Arc::new(move |_| Some(sessions_base_owned.clone()));
        let projects_dir_resolver: ProjectsDirResolver =
            Arc::new(move |_| Some(projects_dir_owned.clone()));
        let resolver = pack_execution_resolver_from_sessions(
            tddy_fs_testing::disk_fs(),
            Arc::new(registry),
            sessions_base_resolver,
            projects_dir_resolver,
        );

        // When
        let execution = resolver(PackExecutionContext {
            os_user: "dev".to_string(),
            project_ref: "my-app".to_string(),
            local_repo_path: local_repo.clone(),
            live_sessions: LiveSessions::none(),
        });

        // Then — newest `updated_at` wins when no session is live, at the path its
        // record names
        assert_eq!(
            execution,
            PackExecution::Remote {
                ssh_config_host: "buildbox".to_string(),
                remote_repo_path: "/home/coder/.tddy/repos/my-app/.worktrees/sess-b".to_string(),
            }
        );
    }

    #[test]
    fn resolver_prefers_the_ssh_session_the_daemon_holds_a_live_agent_for() {
        // Given
        let home = tempfile::tempdir().expect("tempdir");
        let sessions_base = home.path().join(".tddy");
        let projects_dir = sessions_base.join("projects");
        let local_repo = home.path().join("repos").join("app");
        std::fs::create_dir_all(&local_repo).expect("repo");
        let registry = OneRegistry::of(
            &projects_dir,
            vec![ProjectData {
                project_id: "proj-1".to_string(),
                name: "my-app".to_string(),
                git_url: "https://github.com/example/my-app.git".to_string(),
                main_repo_path: local_repo.to_string_lossy().to_string(),
                main_branch_ref: None,
                remote_name: None,
                host_repo_paths: HashMap::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: None,
                orchestrator_defaults: None,
                lifecycle: Default::default(),
            }],
        );
        write_session(
            &sessions_base,
            "sess-a",
            "proj-1",
            "buildbox",
            "/home/coder/.tddy/repos/my-app/.worktrees/sess-a",
            "2026-01-02T00:00:00Z",
        );
        write_session(
            &sessions_base,
            "sess-b",
            "proj-1",
            "buildbox",
            "/home/coder/.tddy/repos/my-app/.worktrees/sess-b",
            "2026-01-03T00:00:00Z",
        );

        let sessions_base_owned = sessions_base.clone();
        let projects_dir_owned = projects_dir.clone();
        let sessions_base_resolver: SessionsBaseResolver =
            Arc::new(move |_| Some(sessions_base_owned.clone()));
        let projects_dir_resolver: ProjectsDirResolver =
            Arc::new(move |_| Some(projects_dir_owned.clone()));
        let resolver = pack_execution_resolver_from_sessions(
            tddy_fs_testing::disk_fs(),
            Arc::new(registry),
            sessions_base_resolver,
            projects_dir_resolver,
        );

        // When
        let execution = resolver(PackExecutionContext {
            os_user: "dev".to_string(),
            project_ref: "my-app".to_string(),
            local_repo_path: local_repo.clone(),
            live_sessions: LiveSessions::of(["sess-a"]),
        });

        // Then — the older session wins because it is the one running
        assert_eq!(
            execution,
            PackExecution::Remote {
                ssh_config_host: "buildbox".to_string(),
                remote_repo_path: "/home/coder/.tddy/repos/my-app/.worktrees/sess-a".to_string(),
            }
        );
    }

    /// `#remote-shell` 10/11: a session record without a worktree path is a record this daemon
    /// did not write; the pack runs locally rather than against a path nobody recorded.
    #[test]
    fn a_remote_pack_for_a_session_without_a_recorded_path_packs_locally_rather_than_guessing() {
        // Given an SSH-backed session whose record names no worktree path
        let home = tempfile::tempdir().expect("tempdir");
        let sessions_base = home.path().join(".tddy");
        let projects_dir = sessions_base.join("projects");
        let local_repo = home.path().join("repos").join("app");
        std::fs::create_dir_all(&local_repo).expect("repo");
        let registry = OneRegistry::of(
            &projects_dir,
            vec![ProjectData {
                project_id: "proj-1".to_string(),
                name: "my-app".to_string(),
                git_url: "https://github.com/example/my-app.git".to_string(),
                main_repo_path: local_repo.to_string_lossy().to_string(),
                main_branch_ref: None,
                remote_name: None,
                host_repo_paths: HashMap::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: None,
                orchestrator_defaults: None,
                lifecycle: Default::default(),
            }],
        );
        write_session(
            &sessions_base,
            "sess-a",
            "proj-1",
            "buildbox",
            "",
            "2026-01-02T00:00:00Z",
        );

        let sessions_base_owned = sessions_base.clone();
        let projects_dir_owned = projects_dir.clone();
        let sessions_base_resolver: SessionsBaseResolver =
            Arc::new(move |_| Some(sessions_base_owned.clone()));
        let projects_dir_resolver: ProjectsDirResolver =
            Arc::new(move |_| Some(projects_dir_owned.clone()));
        let resolver = pack_execution_resolver_from_sessions(
            tddy_fs_testing::disk_fs(),
            Arc::new(registry),
            sessions_base_resolver,
            projects_dir_resolver,
        );

        // When
        let execution = resolver(PackExecutionContext {
            os_user: "dev".to_string(),
            project_ref: "my-app".to_string(),
            local_repo_path: local_repo.clone(),
            live_sessions: LiveSessions::none(),
        });

        // Then — no path is invented for the target
        assert_eq!(
            execution,
            PackExecution::Local {
                repo_path: local_repo
            }
        );
    }
}
