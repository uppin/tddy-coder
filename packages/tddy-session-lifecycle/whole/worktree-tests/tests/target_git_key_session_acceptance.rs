//! Acceptance: a session's start or resume on a target first asks whether the key its git uses
//! there works on its own (`#target-key` 1/3) — through the real `DaemonSessionHost`, the target a
//! stand-in `ssh` on this process's `PATH`.
//!
//! The project's remote is `git@github.com:acme/alpha.git`. The target's `ssh -G` is stood in for
//! (that is how the check reads the target's ssh config), its key is a real `ssh-keygen` key, and
//! its clone of the project is pre-made — so the start's clone step has nothing to reach the
//! network for.
//!
//! PRD: docs/ft/daemon/target-session-ssh-key.md

#[path = "../../../tests/agent_registry_support/mod.rs"]
mod agent_registry_support;
// The runs' resume and liveness checks are the resume suites'; this suite counts runs.
#[allow(dead_code)]
#[path = "../../../tests/agent_run_support/mod.rs"]
mod agent_run_support;
#[path = "../../../tests/cli_harness_support/mod.rs"]
mod cli_harness_support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_rpc::{Code, Request};
use tddy_service::proto::session::{
    session_target, ListSessionsRequest, ResumeSessionRequest,
    SessionService as SessionServiceTrait, SessionTarget, SshTarget, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::remote_target::{write_executable, StandInSshTarget};
use tddy_testing_commons::wait::eventually;

use agent_registry_support::builtin_yaml_as;
use cli_harness_support::{
    a_daemon_config, create_test_repo_with_origin, register_project_with_git_url, session_host,
    VALID_TOKEN,
};

const TEST_PROJECT_ID: &str = "key-check-project";
/// The agent: `claude.yaml` under this id, so its sessions launch through the generic CLI path.
const AGENT_ID: &str = "acme";
const SESSION_TYPE: &str = "acme-cli";
const MODEL: &str = "acme-1";
/// The branch a start names: `claude.yaml` declares `branch_name_required`.
const BRANCH: &str = "acme-work";
/// The ssh `Host` alias the target is known by.
const TARGET_ALIAS: &str = "buildbox";
/// The project's remote, reached over SSH: the key the target's git uses is asked about for it.
const SSH_PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";

/// A safety net for an agent to be observed on the target, not a prediction of how long it takes.
const OBSERVE: Duration = Duration::from_secs(20);

/// The passphrase a target's key is locked with.
const A_PASSPHRASE: &str = "correct horse";

/// A stub agent: appends one line per run — its pid, its working directory and its arguments — to
/// `runs`, prints a banner, then stays up until it is hung up.
fn a_stub_agent(runs: &Path) -> String {
    format!(
        r#"#!/bin/sh
{{ printf '%s\t%s' "$$" "$(/bin/pwd -P)"; for arg in "$@"; do printf '\t%s' "$arg"; done; printf '\n'; }} >> '{runs}'
printf 'ACME UP\n'
while :; do /bin/sleep 0.1; done
"#,
        runs = runs.display()
    )
}

/// A daemon with one registered project whose remote is [`SSH_PROJECT_REMOTE`], the `acme` agent
/// installed on its host, and a target its sessions' agents can run on.
struct ADaemonWithATarget {
    service: Arc<DaemonSessionHost>,
    manager: Arc<CliSessionManager>,
    runs: PathBuf,
    target: StandInSshTarget,
    _repo_dir: tempfile::TempDir,
    _sessions_dir: tempfile::TempDir,
    _stub_dir: tempfile::TempDir,
}

/// A daemon reaching a target that runs the agent: the project it registers is reached over SSH,
/// the key the target answers about is `locked` (a passphrase) or not.
fn a_daemon_reaching_a_target_with_a_key(locked: bool) -> ADaemonWithATarget {
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_dir = tempfile::tempdir().unwrap();
    let sessions_base = std::fs::canonicalize(sessions_dir.path()).unwrap();
    register_project_with_git_url(
        &sessions_base.join("projects"),
        repo_dir.path(),
        TEST_PROJECT_ID,
        SSH_PROJECT_REMOTE,
    );
    let tools = sessions_base.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("acme.yaml"), builtin_yaml_as("claude", AGENT_ID)).unwrap();

    let stub_dir = tempfile::tempdir().unwrap();
    let stub_bin = std::fs::canonicalize(stub_dir.path()).unwrap();
    let runs = stub_bin.join("runs");
    let stub = stub_bin.join(AGENT_ID);
    write_executable(&stub, &a_stub_agent(&runs));

    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let service = Arc::new(
        session_host(
            a_daemon_config(),
            SESSION_TYPE,
            &stub,
            sessions_base.clone(),
            Arc::clone(&manager),
        )
        .with_key_settler(Arc::new(tddy_ssh_key::SshKeyLoader)),
    );
    let target = StandInSshTarget::behind_ssh();
    write_executable(&target.agents_dir().join(AGENT_ID), &a_stub_agent(&runs));
    // `ssh -G`, as the target's own ssh config would answer: its one identity file, `~/` and all.
    // Anything else refuses — nothing on the target reaches out: the cut's fetch is served from
    // the target's own clone through its `insteadOf` (`the_target_holds_the_projects_clone`).
    write_executable(
        &target.agents_dir().join("ssh"),
        "#!/bin/sh\n\
         case \" $* \" in *\" -G \"*)\n\
           echo 'user git'\n\
           echo 'hostname github.com'\n\
           echo 'identityfile ~/.ssh/id_ed25519'\n\
           exit 0;;\n\
         esac\n\
         echo 'nothing but ssh -G is stood in for' >&2\n\
         exit 255\n",
    );
    // The key the target's ssh config names, made by `ssh-keygen` — locked or not.
    std::fs::create_dir_all(target.root.join(".ssh")).unwrap();
    let mut keygen = Command::new("ssh-keygen");
    keygen
        .args(["-q", "-t", "ed25519", "-C", "target", "-N"])
        .arg(if locked { A_PASSPHRASE } else { "" })
        .arg("-f")
        .arg(target.root.join(".ssh/id_ed25519"));
    let made = keygen.output().expect("ssh-keygen runs");
    assert!(
        made.status.success(),
        "the target's key is made: {}",
        String::from_utf8_lossy(&made.stderr)
    );

    ADaemonWithATarget {
        service,
        manager,
        runs,
        target,
        _repo_dir: repo_dir,
        _sessions_dir: sessions_dir,
        _stub_dir: stub_dir,
    }
}

impl ADaemonWithATarget {
    /// The target's clone of the project, as an earlier start would have left it: a repo with one
    /// commit on `master`, its `origin` the project's ssh URL (rewritten to the clone itself), and
    /// the remote-tracking ref a new branch is cut from — so the start's clone step has nothing to
    /// reach the network for.
    fn the_target_holds_the_projects_clone(&self) {
        let repo = self.the_projects_clone_on_the_target();
        std::fs::create_dir_all(&repo).unwrap();
        let run = |args: &[&str]| {
            let ran = tddy_workspace_bins::git_stub::command()
                .args(args)
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "t@t.com")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "t@t.com")
                .current_dir(&repo)
                .output()
                .expect("git runs");
            assert!(
                ran.status.success(),
                "git {:?}: {}",
                args,
                String::from_utf8_lossy(&ran.stderr)
            );
        };
        run(&["init", "-b", "master"]);
        run(&["commit", "--allow-empty", "-m", "init"]);
        run(&["remote", "add", "origin", SSH_PROJECT_REMOTE]);
        run(&["update-ref", "refs/remotes/origin/master", "master"]);
        // The project's ssh URL resolves to this clone itself, so a fetch the start or resume
        // runs on the target never reaches the network (nor needs a git that speaks ssh).
        let instead_of = format!("url.{}.insteadOf", repo.display());
        run(&["config", &instead_of, SSH_PROJECT_REMOTE]);
    }

    /// Where the project's clone lives on the target: under its login's home, named for the URL.
    fn the_projects_clone_on_the_target(&self) -> PathBuf {
        the_projects_clone_on(&self.target)
    }

    /// The key the target's ssh config names, as the target spells it.
    fn the_key_on_the_target(&self) -> PathBuf {
        self.target.root.join(".ssh/id_ed25519")
    }

    /// The target's key, locked with a passphrase after the fact — as when it was fine at the
    /// start and is not at the resume.
    fn the_key_gains_a_passphrase(&self) {
        let locked = Command::new("ssh-keygen")
            .args(["-p", "-P", "", "-N", A_PASSPHRASE, "-f"])
            .arg(self.the_key_on_the_target())
            .output()
            .expect("ssh-keygen runs");
        assert!(
            locked.status.success(),
            "the key is locked: {}",
            String::from_utf8_lossy(&locked.stderr)
        );
    }

    /// The target a start names: the ssh host [`TARGET_ALIAS`].
    fn the_ssh_target(&self) -> SessionTarget {
        SessionTarget {
            kind: Some(session_target::Kind::Ssh(SshTarget {
                config_host: TARGET_ALIAS.to_string(),
            })),
        }
    }

    /// A start of an `acme-cli` session whose agent runs on the target.
    fn a_start_on_the_target(&self) -> StartSessionRequest {
        StartSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            project_id: TEST_PROJECT_ID.to_string(),
            session_type: SESSION_TYPE.to_string(),
            model: MODEL.to_string(),
            branch_worktree_intent: "new_branch_from_base".to_string(),
            new_branch_name: BRANCH.to_string(),
            target: Some(self.the_ssh_target()),
            ..Default::default()
        }
    }

    async fn start(&self, req: StartSessionRequest) -> Result<String, tddy_rpc::Status> {
        self.service
            .start_session(Request::direct(req))
            .await
            .map(|started| started.into_inner().session_id)
    }

    async fn resume(&self, session_id: &str) -> Result<(), tddy_rpc::Status> {
        self.service
            .resume_session(Request::direct(ResumeSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
                legacy_connect: false,
            }))
            .await
            .map(|_| ())
    }

    /// Stop `session_id` as an operator does: signal it, and wait for its terminal to end.
    async fn stop(&self, session_id: &str) {
        use tddy_service::proto::session::{Signal, SignalSessionRequest};
        self.service
            .signal_session(Request::direct(SignalSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
                signal: Signal::Sigterm as i32,
                control_token: String::new(),
            }))
            .await
            .expect("the session is signalled");
        self.the_terminal_has_ended(session_id).await;
    }

    /// Wait until `session_id` has no main terminal, its exit hook settled.
    async fn the_terminal_has_ended(&self, session_id: &str) {
        tddy_testing_commons::wait::eventually_awaiting(
            &format!("session {session_id}'s terminal to end"),
            OBSERVE,
            || async {
                match self.manager.get(session_id).await {
                    None => Ok(()),
                    Some(_) => Err("the terminal is still registered".to_string()),
                }
            },
        )
        .await;
        self.manager.exit_hook_settled(session_id).await;
    }

    /// The sessions the daemon lists.
    async fn listed_session_ids(&self) -> Vec<String> {
        self.service
            .list_sessions(Request::direct(ListSessionsRequest {
                session_token: VALID_TOKEN.to_string(),
                include_peers: false,
                include_starts: false,
            }))
            .await
            .expect("the sessions are listed")
            .into_inner()
            .sessions
            .into_iter()
            .map(|entry| entry.session_id)
            .collect()
    }

    /// The runs of the agent in `worktree` on the target, once there are `count` of them.
    async fn runs_in(&self, worktree: &Path, count: usize) -> Vec<agent_run_support::AnAgentRun> {
        eventually(
            &format!("{count} run(s) of the agent in {}", worktree.display()),
            OBSERVE,
            || {
                let every_run = agent_run_support::read_agent_runs(&self.runs);
                let in_the_worktree: Vec<agent_run_support::AnAgentRun> = every_run
                    .iter()
                    .filter(|run| run.cwd == worktree)
                    .cloned()
                    .collect();
                (in_the_worktree.len() >= count)
                    .then_some(in_the_worktree)
                    .ok_or_else(|| format!("the agent's runs so far: {every_run:?}"))
            },
        )
        .await
    }
}

/// Where the project's clone lives on a stand-in target: under its login's home, named for the
/// URL (`remote_checkout_root`).
fn the_projects_clone_on(target: &StandInSshTarget) -> PathBuf {
    target.root.join(".tddy/repos/alpha")
}

/// The proto of an ssh target, as a start names it.
#[tokio::test]
#[serial_test::serial]
async fn a_start_whose_target_cannot_reach_its_git_is_refused_before_a_worktree_exists() {
    // Given a target whose only key has a passphrase and no agent holds it
    let daemon = a_daemon_reaching_a_target_with_a_key(true);

    // When a start runs its agent there
    let refused = daemon
        .start(daemon.a_start_on_the_target())
        .await
        .expect_err("a locked key with no agent cannot work on its own");

    // Then the start is refused naming the target, the key and every way out tddy offers
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    for named in [
        TARGET_ALIAS,
        "github.com",
        daemon.the_key_on_the_target().to_string_lossy().as_ref(),
        "ssh-agent",
        "passphrase",
        "Forward my SSH agent",
    ] {
        assert!(said.contains(named), "{named:?} is not named in: {said}");
    }
    // And it never tells the operator to load the key by hand
    assert!(
        !said.contains("ssh-add"),
        "a manual ssh-add is suggested in: {said}"
    );

    // And nothing of the start exists: no clone or worktree on the target, no session recorded
    assert_eq!(
        (
            daemon.the_projects_clone_on_the_target().exists(),
            daemon.listed_session_ids().await.is_empty(),
        ),
        (false, true)
    );
}

/// The resume's check, run before anything is re-wired (`#target-key` 1/3).
#[tokio::test]
#[serial_test::serial]
async fn a_resume_refuses_when_the_target_can_no_longer_reach_its_git() {
    // Given a session on a target whose unlocked key let its start through, whose agent was stopped
    let daemon = a_daemon_reaching_a_target_with_a_key(false);
    daemon.the_target_holds_the_projects_clone();
    let session_id = daemon
        .start(daemon.a_start_on_the_target())
        .await
        .expect("an unlocked key on the target lets the start through");
    let worktree = daemon
        .the_projects_clone_on_the_target()
        .join(".worktrees")
        .join(&session_id);
    daemon.runs_in(&worktree, 1).await;
    daemon.stop(&session_id).await;

    // When the key gains a passphrase, and no agent on the target holds it
    daemon.the_key_gains_a_passphrase();

    // Then the resume is refused before anything is re-wired, naming the fix on the target
    let refused = daemon
        .resume(&session_id)
        .await
        .expect_err("a locked key with no agent cannot work on its own");
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    assert!(
        said.contains(TARGET_ALIAS)
            && said.contains(&daemon.the_key_on_the_target().display().to_string())
            && !said.contains("ssh-add"),
        "{said}"
    );

    // And the agent did not run again
    assert_eq!(
        agent_run_support::read_agent_runs(&daemon.runs)
            .into_iter()
            .filter(|run| run.cwd == worktree)
            .count(),
        1
    );
}
