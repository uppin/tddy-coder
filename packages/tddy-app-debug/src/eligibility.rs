//! Which of this daemon's own projects count as tddy-coder projects: those whose normalised
//! `git_url` is in the Settings URL list (`app_debug_tools.project_urls`).
//!
//! Only this daemon's own registries are read — never the peer rows `ListProjects` fans in — and a
//! soft-deleted project never counts.

use std::path::PathBuf;
use std::sync::Arc;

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
    tddy_data_dir: Option<PathBuf>,
    users: tddy_daemon_kernel::config::LiveUsers,
}

impl RegistryProjectSource {
    #[must_use]
    pub fn new(
        tddy_data_dir: Option<PathBuf>,
        users: tddy_daemon_kernel::config::LiveUsers,
    ) -> Self {
        Self {
            tddy_data_dir,
            users,
        }
    }
}

impl ProjectSource for RegistryProjectSource {
    fn projects(&self) -> Vec<ProjectRef> {
        let _ = (&self.tddy_data_dir, &self.users);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement RegistryProjectSource::projects")
    }
}

/// A git remote reduced to `host/owner/repo`: scheme, user, the `host:` form, a trailing `.git` and
/// a trailing `/` dropped; the host lower-cased; the path's case kept. `None` for a string that
/// names no host and path.
#[must_use]
pub fn normalise_git_url(url: &str) -> Option<String> {
    let _ = url;
    // TODO(windows): implement
    unimplemented!("TODO(windows): implement normalise_git_url")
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
        let _ = (&self.projects, project_urls);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement Eligibility::eligible_projects")
    }

    /// Whether `project_id` is eligible against `project_urls` right now.
    #[must_use]
    pub fn is_eligible(&self, project_urls: &[String], project_id: &str) -> bool {
        let _ = (project_urls, project_id);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement Eligibility::is_eligible")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        tddy_daemon_kernel::config::CANONICAL_TDDY_CODER_REMOTES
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

    /// Writes a `projects.yaml` holding one project under `<data_dir>/projects/`.
    fn a_registry_with_one_project(data_dir: &std::path::Path, project_id: &str, git_url: &str) {
        let projects_dir = data_dir.join("projects");
        std::fs::create_dir_all(&projects_dir).expect("create the projects dir");
        std::fs::write(
            projects_dir.join("projects.yaml"),
            format!(
                "projects:\n  - project_id: {project_id}\n    name: {project_id}\n    \
                 git_url: {git_url}\n    main_repo_path: /work/{project_id}\n"
            ),
        )
        .expect("write projects.yaml");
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
        a_registry_with_one_project(
            this_daemon.path(),
            "local",
            "git@github.com:uppin/tddy-coder.git",
        );
        a_registry_with_one_project(a_peer.path(), "peer", "git@github.com:uppin/tddy-coder.git");
        let source = RegistryProjectSource::new(
            Some(this_daemon.path().to_path_buf()),
            tddy_daemon_kernel::config::LiveUsers::new(vec![
                tddy_daemon_kernel::config::UserMapping {
                    github_user: "operator".to_string(),
                    os_user: "testdev".to_string(),
                },
            ]),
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
