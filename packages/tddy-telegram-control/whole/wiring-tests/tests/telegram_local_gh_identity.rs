//! A Telegram start of a Local gh project commits as the host's `gh` login: the real
//! session-identity resolution the daemon's wiring injects, over a stub `gh` logged in as
//! ada. Moved from `workflow_spawn`'s unit tests with the identity port (`#flat-t4 15`).

#[path = "support/telegram_ports.rs"]
mod telegram_ports;

use std::collections::HashMap;

use tddy_projects_api::api::{AccountAssignment, ProjectData};
use tddy_telegram_control::api::SessionIdentityPort;
use telegram_ports::RealSessionIdentity;

fn a_local_gh_project_assigned_cloudflare() -> ProjectData {
    ProjectData {
        project_id: "11111111-2222-4333-8444-555555555555".to_string(),
        name: "alpha".to_string(),
        git_url: "https://github.com/acme/alpha.git".to_string(),
        main_repo_path: "/home/dev/repos/alpha".to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: HashMap::new(),
        accounts: vec![AccountAssignment {
            provider: "cloudflare".to_string(),
            account_id: "acct-edge".to_string(),
        }],
        local_gh: true,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

#[test]
fn a_telegram_start_of_a_local_gh_project_commits_as_the_hosts_gh_login() {
    // Given a Local gh project, and gh logged in to github.com as ada. The stub `gh` is on
    // the child's PATH the account access asks as the OS user, as in the unit test this was.
    let dir = tempfile::tempdir().unwrap();
    let gh = tddy_testing_commons::gh_cli::a_gh_cli(dir.path())
        .logged_in_as("ada", 101)
        .build();
    let os_user = std::env::var("USER").expect("USER must be set");
    let identity = RealSessionIdentity::with_github_cli(
        tddy_fs_testing::disk_fs(),
        tddy_host_service::GithubCli::at(
            gh,
            std::sync::Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
                tddy_fs_testing::disk_fs(),
            )),
        ),
    );

    // When a Telegram start's identity is resolved through the port's real implementation
    let mut environment = identity
        .local_gh_git_environment(&a_local_gh_project_assigned_cloudflare(), &os_user)
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>();
    environment.sort_unstable();

    // Then it acts as ada, told to ask gh, exactly as a dashboard start would — git's ssh
    // routed through the session's wrapper like any other daemon start
    assert_eq!(
        environment,
        [
            "GIT_AUTHOR_EMAIL=101+ada@users.noreply.github.com",
            "GIT_AUTHOR_NAME=ada",
            "GIT_COMMITTER_EMAIL=101+ada@users.noreply.github.com",
            "GIT_COMMITTER_NAME=ada",
            "GIT_SSH_COMMAND=tddy-tools git-ssh",
            "TDDY_GITHUB_SOURCE=local-gh:github.com",
        ]
    );
}
