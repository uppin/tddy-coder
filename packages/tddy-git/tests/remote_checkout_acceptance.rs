//! A target session's checkout lives under the target user's home and is cut like a local one
//! (`#remote-shell` 10/11).
//!
//! The target is an in-memory remote shell scripted with what the real target would print, and
//! every command the cut runs is recorded, so a test states the exact path and branch that reach
//! the target. No `ssh`, no `git`, no network.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-16-remote-shell-remote-checkout-root.md

use pretty_assertions::assert_eq;
use std::time::Duration;
use tddy_git::{
    remote_checkout_root, remote_worktree_setup_budget, repository_name_of, setup_remote_worktree,
    RemoteBranch, RemoteCheckout, RemoteCheckoutError, RemoteWorktreeRequest,
    REMOTE_GIT_TRANSFER_DEADLINE,
};
use tddy_remote_shell::{AuthPromptKind, ExecOutput, InMemoryShell, RemoteShellError, ShellCall};

/// The project, as its registry names it.
const QAPE_HQ: &str = "git@github.com:wix-private/qape-hq.git";
/// The Coder workspace's user's home: not `dev`'s, and not the daemon's.
const WORKSPACE_HOME: &str = "/home/coder";
const SESSION: &str = "01a1b2c3-remote-dev";

/// A target whose user's home is `home`, answering the home probe as a pty-merging
/// transport delivers it: the shell's start marker and the probe's own sentinels around
/// the home, with the carriage returns a pty adds. The sentinels spell exactly what
/// `remote_checkout_root` prints around `$HOME`.
fn a_target_whose_home_is(home: &'static str) -> InMemoryShell {
    let shell = InMemoryShell::new("coder.remote-dev");
    shell.answers_when(move |request| {
        request.command.contains("$HOME").then(|| {
            ExecOutput::succeeded(
                format!(
                    "tddy-coder-shell: the command is running\r\n\
                     TDDY_REMOTE_HOME_BEGIN:{home}:TDDY_REMOTE_HOME_END\r\n"
                )
                .into_bytes(),
            )
        })
    });
    shell
}

/// That target, answering every git command with success — a clone that exists and fetches.
fn a_workspace_whose_home_is(home: &'static str) -> InMemoryShell {
    let shell = a_target_whose_home_is(home);
    shell.answers_when(|request| {
        request
            .command
            .contains("git ")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });
    shell
}

fn a_new_branch_from(name: &str, base_ref: &str) -> RemoteWorktreeRequest {
    RemoteWorktreeRequest {
        git_url: QAPE_HQ.to_string(),
        session_id: SESSION.to_string(),
        branch: RemoteBranch::NewFrom {
            name: name.to_string(),
            base_ref: Some(base_ref.to_string()),
        },
    }
}

fn the_existing_branch(name: &str) -> RemoteWorktreeRequest {
    RemoteWorktreeRequest {
        git_url: QAPE_HQ.to_string(),
        session_id: SESSION.to_string(),
        branch: RemoteBranch::Existing {
            name: name.to_string(),
        },
    }
}

/// Every command the target ran, as one text, so a test can say what reached it.
fn everything_run_on(shell: &InMemoryShell) -> String {
    shell.commands_run().join("\n")
}

fn the_root() -> String {
    format!("{WORKSPACE_HOME}/.tddy/repos/qape-hq")
}

#[test]
fn the_repository_name_is_the_urls_last_segment_without_git() {
    assert_eq!(
        (
            repository_name_of(QAPE_HQ),
            repository_name_of("https://github.com/wix-private/qape-hq.git"),
            repository_name_of("https://github.com/wix-private/qape-hq"),
        ),
        (
            "qape-hq".to_string(),
            "qape-hq".to_string(),
            "qape-hq".to_string()
        )
    );
}

#[tokio::test]
async fn the_checkout_root_is_under_the_target_users_home() {
    // Given a workspace whose user's home is /home/coder
    let workspace = a_target_whose_home_is(WORKSPACE_HOME);

    // When the root is resolved
    let root = remote_checkout_root(&workspace, QAPE_HQ).await;

    // Then it is that home, tddy's repos directory, the repository — never a path of this host's
    assert_eq!(root, Ok(the_root()));
}

#[tokio::test]
async fn a_target_whose_home_cannot_be_read_is_refused_with_its_words() {
    // Given a target whose shell cannot print its home
    let target = InMemoryShell::new("buildbox");
    target.answers_when(|request| {
        request
            .command
            .contains("$HOME")
            .then(|| ExecOutput::exited(127, b"sh: printf: not found".to_vec()))
    });

    // When
    let root = remote_checkout_root(&target, QAPE_HQ).await;

    // Then the refusal carries what the target said
    assert_eq!(
        root,
        Err(RemoteCheckoutError::HomeUnresolved(
            "sh: printf: not found".to_string()
        ))
    );
}

#[tokio::test]
async fn a_new_branch_is_cut_from_its_base_ref_on_the_target() {
    // Given
    let workspace = a_workspace_whose_home_is(WORKSPACE_HOME);

    // When the start asks for feature/hooks off origin/main
    let checkout = setup_remote_worktree(
        &workspace,
        &a_new_branch_from("feature/hooks", "origin/main"),
    )
    .await;

    // Then the worktree is under the root, on that branch, cut from that base
    let root = the_root();
    assert_eq!(
        checkout,
        Ok(RemoteCheckout {
            root: root.clone(),
            worktree: format!("{root}/.worktrees/{SESSION}"),
            branch: "feature/hooks".to_string(),
        })
    );
    let run = everything_run_on(&workspace);
    assert!(
        run.contains(&format!(
            "worktree add -b 'feature/hooks' '{root}/.worktrees/{SESSION}' 'origin/main'"
        )),
        "the cut names the branch and its base:\n{run}"
    );
}

#[tokio::test]
async fn an_existing_branch_is_checked_out_on_the_target() {
    // Given
    let workspace = a_workspace_whose_home_is(WORKSPACE_HOME);

    // When the start asks for the branch fix/login the clone already has
    let checkout = setup_remote_worktree(&workspace, &the_existing_branch("fix/login")).await;

    // Then that branch is checked out, and no branch is created
    let root = the_root();
    assert_eq!(
        checkout.map(|checkout| checkout.branch),
        Ok("fix/login".to_string())
    );
    let run = everything_run_on(&workspace);
    assert!(
        run.contains(&format!(
            "worktree add '{root}/.worktrees/{SESSION}' 'fix/login'"
        )) && !run.contains(" -b "),
        "the existing branch is checked out as is:\n{run}"
    );
}

#[tokio::test]
async fn a_cut_names_no_tddy_session_branch() {
    // Given
    let workspace = a_workspace_whose_home_is(WORKSPACE_HOME);

    // When
    let _ = setup_remote_worktree(
        &workspace,
        &a_new_branch_from("feature/hooks", "origin/main"),
    )
    .await;

    // Then nothing the target ran names the branch the old cut invented, or the fixture path
    let run = everything_run_on(&workspace);
    assert!(
        !run.contains("tddy-") && !run.contains("/home/dev"),
        "no `tddy-<session>` branch and no fixture path:\n{run}"
    );
}

#[tokio::test]
async fn a_home_answer_without_the_probes_sentinels_is_refused_with_its_words() {
    // Given a target that answers the home probe with words the probe did not frame
    let target = InMemoryShell::new("coder.remote-dev");
    target.answers_when(|request| {
        request
            .command
            .contains("$HOME")
            .then(|| ExecOutput::succeeded(b"some banner the shell printed".to_vec()))
    });

    // When
    let root = remote_checkout_root(&target, QAPE_HQ).await;

    // Then the answer is not taken for a home, and the refusal carries the target's words
    assert_eq!(
        root,
        Err(RemoteCheckoutError::HomeUnresolved(
            "some banner the shell printed".to_string()
        ))
    );
}

#[tokio::test]
async fn a_fetch_that_fails_is_a_fetch_failure_not_an_unreachable_target() {
    // Given a workspace with a clone already there, whose `git fetch` the target refuses
    let workspace = a_target_whose_home_is(WORKSPACE_HOME);
    workspace.answers_when(|request| {
        request
            .command
            .contains("fetch")
            .then(|| ExecOutput::exited(128, b"fatal: unable to connect to github.com".to_vec()))
    });
    workspace.answers_when(|request| {
        // `test -d <root>/.git`: the clone is already there.
        request
            .command
            .contains(".git")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });

    // When
    let checkout = setup_remote_worktree(
        &workspace,
        &a_new_branch_from("feature/hooks", "origin/main"),
    )
    .await;

    // Then the failure names the fetch step and carries the target's words, and no
    // command the cut ran carried the polluted home the pty delivered
    assert_eq!(
        checkout,
        Err(RemoteCheckoutError::Fetch(
            "fatal: unable to connect to github.com".to_string()
        ))
    );
    let shown = RemoteCheckoutError::Fetch("fatal: unable to connect to github.com".to_string())
        .to_string();
    assert!(
        shown.contains("fetching on the target failed") && !shown.contains("unreachable"),
        "the fetch step is named, never unreachable: {shown}"
    );
    let run = everything_run_on(&workspace);
    assert!(
        run.contains(&format!("test -d '{}/.git'", the_root()))
            && !run.contains("tddy-coder-shell")
            && !run.contains('\r'),
        "every later command names the clean home:\n{run}"
    );
}

#[tokio::test]
async fn a_clone_that_fails_reports_the_targets_words() {
    // Given a workspace with no clone yet, whose `git clone` the forge refuses
    let workspace = a_target_whose_home_is(WORKSPACE_HOME);
    workspace.answers_when(|request| {
        request.command.contains("git clone").then(|| {
            ExecOutput::exited(
                128,
                b"fatal: could not read Username for 'https://github.com'".to_vec(),
            )
        })
    });
    workspace.answers_when(|request| {
        // `test -d <root>/.git`: there is no clone yet.
        request
            .command
            .contains(".git")
            .then(|| ExecOutput::exited(1, Vec::new()))
    });

    // When
    let checkout = setup_remote_worktree(
        &workspace,
        &a_new_branch_from("feature/hooks", "origin/main"),
    )
    .await;

    // Then the refusal names the URL and carries git's words from the target
    assert_eq!(
        checkout,
        Err(RemoteCheckoutError::Clone {
            url: QAPE_HQ.to_string(),
            stderr: "fatal: could not read Username for 'https://github.com'".to_string(),
        })
    );
}

/// A request for a new branch that names no base, of a project whose URL is `git_url`.
fn a_new_branch_naming_no_base(name: &str, git_url: &str) -> RemoteWorktreeRequest {
    RemoteWorktreeRequest {
        git_url: git_url.to_string(),
        session_id: SESSION.to_string(),
        branch: RemoteBranch::NewFrom {
            name: name.to_string(),
            base_ref: None,
        },
    }
}

/// [`a_workspace_whose_home_is`], whose clone holds `found` (one of the default bases) once
/// fetched, as the base probe prints it — between its sentinels, through a pty-merging transport.
fn a_workspace_whose_clone_holds(found: &'static str) -> InMemoryShell {
    let shell = a_target_whose_home_is(WORKSPACE_HOME);
    shell.answers_when(move |request| {
        request.command.contains("TDDY_REMOTE_BASE_BEGIN").then(|| {
            ExecOutput::succeeded(
                format!("TDDY_REMOTE_BASE_BEGIN:{found}:TDDY_REMOTE_BASE_END\r\n").into_bytes(),
            )
        })
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("git ")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });
    shell
}

/// The base the target's `git worktree add -b` was given: its last argument, unquoted.
fn the_base_cut_from(shell: &InMemoryShell) -> Option<String> {
    shell
        .commands_run()
        .iter()
        .find(|command| command.contains("worktree add -b"))
        .and_then(|command| command.rsplit(' ').next().map(str::to_string))
        .map(|base| base.trim_matches('\'').to_string())
}

#[tokio::test]
async fn a_new_branch_naming_no_base_is_cut_from_the_clones_fetched_main_branch() {
    // Given a workspace whose clone holds origin/main once fetched
    let shell = a_workspace_whose_clone_holds("origin/main");

    // When a new branch naming no base is cut there
    setup_remote_worktree(
        &shell,
        &a_new_branch_naming_no_base("feature/hooks", QAPE_HQ),
    )
    .await
    .expect("the cut succeeds");

    // Then it branches from the fetched origin/main, never the clone's HEAD
    assert_eq!(the_base_cut_from(&shell), Some("origin/main".to_string()));
}

#[tokio::test]
async fn a_new_branch_of_a_project_with_no_url_is_cut_from_its_clones_only_commit() {
    // Given a project with no URL yet, whose clone on the target is initialised in place
    let shell = a_workspace_whose_home_is(WORKSPACE_HOME);

    // When a new branch naming no base is cut there
    setup_remote_worktree(&shell, &a_new_branch_naming_no_base("feature/hooks", ""))
        .await
        .expect("the cut succeeds");

    // Then it branches from the clone's HEAD: a clone with no remote has no other base
    assert_eq!(the_base_cut_from(&shell), Some("HEAD".to_string()));
}

#[tokio::test]
async fn a_clone_with_no_default_base_refuses_a_new_branch_naming_none() {
    // Given a workspace whose clone has none of the default bases once fetched
    let shell = a_workspace_whose_home_is(WORKSPACE_HOME);

    // When a new branch naming no base is cut there
    let refused = setup_remote_worktree(
        &shell,
        &a_new_branch_naming_no_base("feature/hooks", QAPE_HQ),
    )
    .await
    .expect_err("a clone with nothing to branch from refuses the cut");

    // Then the refusal names the clone, and no worktree was added
    assert_eq!(
        (refused, everything_run_on(&shell).contains("worktree add")),
        (
            RemoteCheckoutError::NoDefaultBase { root: the_root() },
            false
        )
    );
}

/// The request the target was sent for the first command containing `needle`.
fn the_request_for(shell: &InMemoryShell, needle: &str) -> tddy_remote_shell::ExecRequest {
    shell
        .calls()
        .into_iter()
        .find_map(|call| match call {
            ShellCall::Exec(request) if request.command.contains(needle) => Some(request),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no command containing {needle:?} reached the target"))
}

/// A workspace with no clone yet, whose every git command succeeds.
fn a_workspace_with_no_clone_yet() -> InMemoryShell {
    let shell = a_target_whose_home_is(WORKSPACE_HOME);
    shell.answers_when(|request| {
        // `test -d <root>/.git`: there is no clone yet.
        request
            .command
            .starts_with("test -d")
            .then(|| ExecOutput::exited(1, Vec::new()))
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("git ")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });
    shell
}

#[tokio::test]
async fn the_clone_and_the_fetch_are_given_the_long_transfer_deadline() {
    // Given a workspace with no clone yet
    let shell = a_workspace_with_no_clone_yet();

    // When a worktree is cut there
    setup_remote_worktree(&shell, &a_new_branch_from("feature/hooks", "origin/main"))
        .await
        .expect("the cut succeeds");

    // Then the clone and the fetch run under the transfer deadline — hours, not the default minute
    assert_eq!(
        (
            the_request_for(&shell, "git clone").deadline,
            the_request_for(&shell, "fetch --all").deadline,
        ),
        (REMOTE_GIT_TRANSFER_DEADLINE, REMOTE_GIT_TRANSFER_DEADLINE)
    );
    assert!(
        REMOTE_GIT_TRANSFER_DEADLINE >= Duration::from_secs(4 * 60 * 60),
        "a clone of a big repository over a slow link takes hours: {REMOTE_GIT_TRANSFER_DEADLINE:?}"
    );
}

#[tokio::test]
async fn the_clone_and_the_fetch_never_prompt_for_a_credential() {
    // Given a workspace with no clone yet
    let shell = a_workspace_with_no_clone_yet();

    // When a worktree is cut there
    setup_remote_worktree(&shell, &a_new_branch_from("feature/hooks", "origin/main"))
        .await
        .expect("the cut succeeds");

    // Then git is told not to prompt on the pty `coder ssh` allocates, and so is the Git
    // Credential Manager — a missing credential fails at once with git's own words
    for needle in ["git clone", "fetch --all"] {
        let command = the_request_for(&shell, needle).command;
        assert!(
            command.starts_with("GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git "),
            "{needle} runs non-interactively: {command}"
        );
    }
}

#[tokio::test]
async fn a_clone_that_gets_no_answer_says_it_ran_out_of_the_transfer_deadline() {
    // Given a workspace with no clone yet, whose clone never answers
    let shell = a_workspace_with_no_clone_yet();
    shell.hangs_on(format!(
        "GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git clone '{QAPE_HQ}' '{}'",
        the_root()
    ));

    // When
    let refused = setup_remote_worktree(&shell, &a_new_branch_from("feature/hooks", "origin/main"))
        .await
        .expect_err("a clone that never answers fails the cut");

    // Then the failure is the shell's timeout after the transfer deadline, not the default minute
    assert!(
        matches!(
            &refused,
            RemoteCheckoutError::Shell(RemoteShellError::TimedOut { after, .. })
                if *after == REMOTE_GIT_TRANSFER_DEADLINE
        ),
        "timed out after the transfer deadline: {refused:?}"
    );
}

#[tokio::test]
async fn a_clone_stopped_on_a_credential_prompt_fails_at_once_needing_authentication() {
    // Given a Coder workspace with no clone yet, whose git askpass prints where to authenticate
    // and then waits for good — no linked GitHub account in Coder's external auth
    let shell = a_workspace_with_no_clone_yet();
    let url = "https://coder.example.com/external-auth/github";
    shell.complains_then_hangs(
        format!(
            "GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git clone '{QAPE_HQ}' '{}'",
            the_root()
        ),
        format!(
            "Cloning into '{}'...\nOpen the following URL to authenticate with Git: {url}\n",
            the_root()
        ),
    );

    // When the cut runs, and is given two seconds rather than the transfer deadline
    let refused = tokio::time::timeout(
        Duration::from_secs(2),
        setup_remote_worktree(&shell, &a_new_branch_from("feature/hooks", "origin/main")),
    )
    .await
    .expect("the cut did not wait on the prompt")
    .expect_err("a clone waiting on a credential fails the cut");

    // Then the cut failed on the shell's needs-authentication, naming Coder's page
    assert_eq!(
        refused,
        RemoteCheckoutError::Shell(RemoteShellError::NeedsAuthentication {
            address: tddy_remote_shell::RemoteShell::address(&shell),
            kind: AuthPromptKind::CoderExternalAuth,
            url: Some(url.to_string()),
        })
    );
}

#[tokio::test]
async fn a_clone_and_a_fetch_fail_on_an_auth_prompt_and_never_clear_the_askpass() {
    // Given a workspace with no clone yet
    let shell = a_workspace_with_no_clone_yet();

    // When the cut runs
    setup_remote_worktree(&shell, &a_new_branch_from("feature/hooks", "origin/main"))
        .await
        .expect("the cut");

    // Then the clone and the fetch each ask to fail on a credential prompt
    for needle in ["git clone", "fetch --all"] {
        let request = the_request_for(&shell, needle);
        assert!(
            request.fail_on_auth_prompt,
            "{needle} fails on an auth prompt: {request:?}"
        );
        // And neither clears the askpass: Coder's external auth, once linked, answers through it
        assert!(
            !request.command.contains("GIT_ASKPASS"),
            "{needle} leaves GIT_ASKPASS alone: {}",
            request.command
        );
    }
}

#[test]
fn a_setup_budget_never_cuts_the_transfer_deadline_short() {
    // Given the daemon's default clone/spawn budget of five minutes, and an operator's longer one
    let (default_budget, longer_budget) =
        (Duration::from_secs(300), REMOTE_GIT_TRANSFER_DEADLINE * 2);

    // Then the setup gets at least the transfer deadline, and a longer budget is kept
    assert_eq!(
        (
            remote_worktree_setup_budget(default_budget),
            remote_worktree_setup_budget(longer_budget),
        ),
        (REMOTE_GIT_TRANSFER_DEADLINE, longer_budget)
    );
}
