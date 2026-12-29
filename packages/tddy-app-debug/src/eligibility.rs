//! Which of this daemon's own projects count as tddy-coder projects: those whose normalised
//! `git_url` is in the Settings URL list (`app_debug_tools.project_urls`).
//!
//! Only this daemon's own registries are read — never the peer rows `ListProjects` fans in — and a
//! soft-deleted project never counts.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_projects_api::api::ProjectStore;

/// One project as eligibility reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRef {
    pub project_id: String,
    pub name: String,
    pub git_url: String,
    /// The OS user whose registry holds the project.
    pub os_user: String,
    pub deleted: bool,
}

/// This daemon's own projects.
pub trait ProjectSource: Send + Sync {
    /// Every project in this daemon's own registries, deleted ones included.
    fn projects(&self) -> Vec<ProjectRef>;
}

/// The production source: every mapped OS user's `projects.yaml` under this daemon's data dir.
pub struct RegistryProjectSource {
    /// The registries are read through this port.
    store: Arc<dyn ProjectStore>,
    tddy_data_dir: Option<PathBuf>,
    users: tddy_daemon_kernel_config::LiveUsers,
    /// The per-user path layout (`#flat-ports` p10): the kernel's real resolver, built and
    /// injected by the wiring crate.
    user_dirs: std::sync::Arc<dyn tddy_daemon_kernel_api::api::UserDirs>,
}

impl RegistryProjectSource {
    #[must_use]
    pub fn new(
        store: Arc<dyn ProjectStore>,
        tddy_data_dir: Option<PathBuf>,
        users: tddy_daemon_kernel_config::LiveUsers,
        user_dirs: std::sync::Arc<dyn tddy_daemon_kernel_api::api::UserDirs>,
    ) -> Self {
        Self {
            store,
            tddy_data_dir,
            users,
            user_dirs,
        }
    }
}

impl ProjectSource for RegistryProjectSource {
    fn projects(&self) -> Vec<ProjectRef> {
        let mut projects = Vec::new();
        let mut read_dirs: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
        for mapping in self.users.snapshot() {
            let Some(base) = self
                .user_dirs
                .sessions_base_for_user(&mapping.os_user, self.tddy_data_dir.as_deref())
            else {
                continue;
            };
            let projects_dir = base.join("projects");
            if !read_dirs.insert(projects_dir.clone()) {
                continue;
            }
            let rows = match self.store.read_projects(&projects_dir) {
                Ok(rows) => rows,
                Err(e) => {
                    log::warn!(
                        "app debug eligibility: the project registry at {} is unreadable, so none \
                         of its projects count: {e}",
                        projects_dir.display()
                    );
                    continue;
                }
            };
            projects.extend(rows.into_iter().map(|row| ProjectRef {
                project_id: row.project_id,
                name: row.name,
                git_url: row.git_url,
                os_user: mapping.os_user.clone(),
                deleted: row.lifecycle.is_deleted(),
            }));
        }
        projects
    }
}

/// A git remote reduced to `host/owner/repo`: scheme, user, the `host:` form, a trailing `.git` and
/// a trailing `/` dropped; the host lower-cased; the path's case kept. `None` for a string that
/// names no host and path.
#[must_use]
pub fn normalise_git_url(url: &str) -> Option<String> {
    // Drop the scheme.
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest,
        None => url,
    };
    // Drop the `user@` — only when it stands before the host, never an `@` inside the path.
    let rest = match rest.find('/') {
        Some(slash) if rest[..slash].contains('@') => {
            &rest[rest.find('@').expect("the '@' the slice above found") + 1..]
        }
        _ => rest,
    };
    // Split host from path. The colon is either an scp-style `host:path` separator or a port.
    let (host, path) = match (rest.find(':'), rest.find('/')) {
        (Some(colon), Some(slash)) if colon < slash => {
            let port_or_path = &rest[colon + 1..slash];
            if !port_or_path.is_empty() && port_or_path.bytes().all(|b| b.is_ascii_digit()) {
                (&rest[..colon], &rest[slash + 1..])
            } else {
                (&rest[..colon], &rest[colon + 1..])
            }
        }
        (Some(colon), None) => (&rest[..colon], &rest[colon + 1..]),
        (None, Some(slash)) => (&rest[..slash], &rest[slash + 1..]),
        _ => return None,
    };
    if host.is_empty() || path.is_empty() {
        return None;
    }
    // Trim the trailing slashes, then the trailing `.git`.
    let mut path = path.trim_end_matches('/');
    if path.len() >= 4 && path[path.len() - 4..].eq_ignore_ascii_case(".git") {
        path = &path[..path.len() - 4];
    }
    if path.is_empty() {
        return None;
    }
    Some(format!("{}/{}", host.to_ascii_lowercase(), path))
}

/// Decides which projects are eligible against a URL list.
pub struct Eligibility {
    projects: Arc<dyn ProjectSource>,
}

impl Eligibility {
    #[must_use]
    pub fn new(projects: Arc<dyn ProjectSource>) -> Self {
        Self { projects }
    }

    /// The live, non-deleted projects whose normalised `git_url` is in `project_urls`.
    #[must_use]
    pub fn eligible_projects(&self, project_urls: &[String]) -> Vec<ProjectRef> {
        let listed: std::collections::HashSet<&str> =
            project_urls.iter().map(String::as_str).collect();
        self.projects
            .projects()
            .into_iter()
            .filter(|project| {
                !project.deleted
                    && normalise_git_url(&project.git_url)
                        .is_some_and(|normalised| listed.contains(normalised.as_str()))
            })
            .collect()
    }

    /// Whether `project_id` is eligible against `project_urls` right now.
    #[must_use]
    pub fn is_eligible(&self, project_urls: &[String], project_id: &str) -> bool {
        self.eligible_projects(project_urls)
            .iter()
            .any(|project| project.project_id == project_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_projects_api::api::ProjectData;

    /// The user-dir layout the tests hand the sources: the config dir is the single source of
    /// truth, exactly as the kernel's real resolver answers, and the per-user fallbacks the tests
    /// never exercise come back empty.
    struct TestDataDir(PathBuf);

    impl tddy_daemon_kernel_api::api::UserDirs for TestDataDir {
        fn sessions_base_for_user(
            &self,
            _os_user: &str,
            config_dir: Option<&std::path::Path>,
        ) -> Option<PathBuf> {
            config_dir
                .map(|d| d.to_path_buf())
                .or_else(|| Some(self.0.clone()))
        }

        fn projects_path_for_user(
            &self,
            os_user: &str,
            config_dir: Option<&std::path::Path>,
        ) -> Option<PathBuf> {
            self.sessions_base_for_user(os_user, config_dir)
                .map(|base| base.join("projects"))
        }

        fn repos_base_for_user(&self, _os_user: &str, _repos_base_path: &str) -> Option<PathBuf> {
            None
        }
    }

    /// A fixed set of projects, as one daemon's registries would hold them.
    struct Projects(Vec<ProjectRef>);

    impl ProjectSource for Projects {
        fn projects(&self) -> Vec<ProjectRef> {
            self.0.clone()
        }
    }

    fn a_project(project_id: &str, git_url: &str) -> ProjectRef {
        ProjectRef {
            project_id: project_id.to_string(),
            name: project_id.to_string(),
            git_url: git_url.to_string(),
            os_user: "testdev".to_string(),
            deleted: false,
        }
    }

    fn the_canonical_list() -> Vec<String> {
        tddy_daemon_kernel_config::CANONICAL_TDDY_CODER_REMOTES
            .iter()
            .map(|url| (*url).to_string())
            .collect()
    }

    #[test]
    fn ssh_https_and_dot_git_forms_of_one_remote_normalise_to_the_same_entry() {
        // Given four spellings of the same remote
        let spellings = [
            "git@github.com:uppin/tddy-coder.git",
            "https://github.com/uppin/tddy-coder",
            "ssh://git@GitHub.com/uppin/tddy-coder.git/",
            "https://user@github.com/uppin/tddy-coder.git",
        ];

        // When each is normalised
        let normalised: Vec<Option<String>> =
            spellings.iter().map(|url| normalise_git_url(url)).collect();

        // Then they are one list entry
        assert_eq!(
            normalised,
            vec![Some("github.com/uppin/tddy-coder".to_string()); 4]
        );
    }

    /// The registries the tests hand the source, keyed by projects directory.
    #[derive(Default)]
    struct Registries(std::collections::HashMap<PathBuf, Vec<ProjectData>>);

    impl ProjectStore for Registries {
        fn find_project(
            &self,
            _projects_dir: &std::path::Path,
            _project_id: &str,
        ) -> anyhow::Result<Option<ProjectData>> {
            unimplemented!("eligibility reads whole registries")
        }

        fn find_project_by_ref(
            &self,
            _projects_dir: &std::path::Path,
            _project_ref: &str,
        ) -> anyhow::Result<Option<ProjectData>> {
            unimplemented!("eligibility reads whole registries")
        }

        fn read_projects(
            &self,
            projects_dir: &std::path::Path,
        ) -> anyhow::Result<Vec<ProjectData>> {
            Ok(self.0.get(projects_dir).cloned().unwrap_or_default())
        }

        fn main_repo_path_for_host(
            &self,
            _projects_dir: &std::path::Path,
            _project_id: &str,
            _host_key: &str,
        ) -> anyhow::Result<Option<String>> {
            unimplemented!("eligibility reads no checkout path")
        }

        fn effective_remote_name_for_project(
            &self,
            _git: &tddy_projects_api::api::GitProgram,
            _plumbing: &dyn tddy_git_api::api::GitPlumbing,
            _projects_dir: &std::path::Path,
            _project_id: &str,
            _repo_root: &std::path::Path,
        ) -> anyhow::Result<String> {
            unimplemented!("eligibility runs no git")
        }
    }

    /// Registers one project under `<data_dir>/projects/`.
    fn a_registry_with_one_project(
        registries: &mut Registries,
        data_dir: &std::path::Path,
        project_id: &str,
        git_url: &str,
    ) {
        registries.0.insert(
            data_dir.join("projects"),
            vec![ProjectData {
                project_id: project_id.to_string(),
                name: project_id.to_string(),
                git_url: git_url.to_string(),
                main_repo_path: format!("/work/{project_id}"),
                main_branch_ref: None,
                remote_name: None,
                host_repo_paths: Default::default(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: None,
                orchestrator_defaults: None,
                lifecycle: Default::default(),
            }],
        );
    }

    // Restated from the planned `a_peers_project_never_makes_this_daemon_eligible` (operator,
    // 2026-12-06): peer rows exist only in `ListProjects`' fan-out, which eligibility never calls,
    // so the observable promise is that the production source reads this daemon's own registries
    // and nothing else.
    #[test]
    fn the_registry_source_lists_only_this_daemons_own_projects() {
        // Given this daemon's data dir with one tddy-coder project, and another daemon's data dir
        // with a second one on the same remote
        let this_daemon = tempfile::tempdir().expect("this daemon's data dir");
        let a_peer = tempfile::tempdir().expect("a peer daemon's data dir");
        let mut registries = Registries::default();
        a_registry_with_one_project(
            &mut registries,
            this_daemon.path(),
            "local",
            "git@github.com:uppin/tddy-coder.git",
        );
        a_registry_with_one_project(
            &mut registries,
            a_peer.path(),
            "peer",
            "git@github.com:uppin/tddy-coder.git",
        );
        let source = RegistryProjectSource::new(
            Arc::new(registries),
            Some(this_daemon.path().to_path_buf()),
            tddy_daemon_kernel_config::LiveUsers::new(vec![
                tddy_daemon_kernel_config::UserMapping {
                    github_user: "operator".to_string(),
                    os_user: "testdev".to_string(),
                },
            ]),
            std::sync::Arc::new(TestDataDir(this_daemon.path().to_path_buf())),
        );

        // When this daemon's eligibility is computed against the canonical list
        let eligible: Vec<String> = Eligibility::new(Arc::new(source))
            .eligible_projects(&the_canonical_list())
            .into_iter()
            .map(|project| project.project_id)
            .collect();

        // Then only its own project counts
        assert_eq!(eligible, vec!["local".to_string()]);
    }

    #[test]
    fn a_soft_deleted_project_is_not_eligible() {
        // Given a live and a soft-deleted project on the same canonical remote
        let mut deleted = a_project("deleted", "git@github.com:uppin/tddy-coder.git");
        deleted.deleted = true;
        let eligibility = Eligibility::new(Arc::new(Projects(vec![
            a_project("live", "https://github.com/uppin/tddy-coder.git"),
            deleted,
        ])));

        // When the eligible projects are listed against the canonical list
        let eligible: Vec<String> = eligibility
            .eligible_projects(&the_canonical_list())
            .into_iter()
            .map(|project| project.project_id)
            .collect();

        // Then only the live one counts
        assert_eq!(eligible, vec!["live".to_string()]);
        assert!(!eligibility.is_eligible(&the_canonical_list(), "deleted"));
    }

    #[test]
    fn a_string_naming_no_host_and_path_normalises_to_nothing() {
        // Given strings that name no remote
        // When each is normalised
        // Then none becomes a list entry
        assert_eq!(
            ["", "not a url", "https://", "github.com"].map(normalise_git_url),
            [None, None, None, None]
        );
    }

    #[test]
    fn an_ssh_url_with_a_port_keeps_only_host_and_path() {
        // Given an ssh:// remote naming its port
        // When it is normalised
        // Then the port is dropped like the scheme and user
        assert_eq!(
            normalise_git_url("ssh://git@github.com:22/uppin/tddy-coder.git"),
            Some("github.com/uppin/tddy-coder".to_string())
        );
    }

    #[test]
    fn the_host_is_lower_cased_and_the_path_keeps_its_case() {
        // Given a remote with an upper-case host and a mixed-case path
        // When it is normalised
        // Then only the host is lowered
        assert_eq!(
            normalise_git_url("https://GitHub.COM/Uppin/Tddy-Coder/"),
            Some("github.com/Uppin/Tddy-Coder".to_string())
        );
    }

    #[test]
    fn a_project_on_a_remote_outside_the_list_is_not_eligible() {
        // Given a project on an unrelated remote
        let eligibility = Eligibility::new(Arc::new(Projects(vec![a_project(
            "other",
            "git@github.com:someone/elsewhere.git",
        )])));

        // When it is checked against the canonical list
        // Then it does not count
        assert!(eligibility
            .eligible_projects(&the_canonical_list())
            .is_empty());
        assert!(!eligibility.is_eligible(&the_canonical_list(), "other"));
    }
}
