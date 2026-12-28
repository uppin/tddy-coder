//! `RecordedShell` reports every call it makes: the target, the caller's command, how long it took
//! and how it ended (`#coder-start` 8/10).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_remote_shell::{RecordedShell, RemoteShell};
use tddy_remote_shell_testing::{
    ExecOutput, ExecRequest, InMemoryShell, RemoteCallId, RemoteCallOutcome, RemoteCallReport,
    RemoteCallSink, RemoteCallStart,
};

/// A clone that waits on Coder's external auth, as `coder gitaskpass` makes it wait.
const A_CLONE_WAITING_ON_A_CREDENTIAL: &str =
    "git clone https://github.com/acme/widgets.git /home/coder/.tddy/repos/widgets";

/// What `coder gitaskpass` prints before it blocks.
const THE_EXTERNAL_AUTH_PROMPT: &str =
    "Open the following URL to authenticate with Git: https://coder.example.com/external-auth/github";

/// Bounds a step that would otherwise wait on a call that never ends.
const STEP_BUDGET: Duration = Duration::from_secs(5);

/// A sink that keeps what it is told.
#[derive(Default)]
struct ASink {
    started: Mutex<Vec<RemoteCallStart>>,
    lines: Mutex<Vec<(RemoteCallId, String)>>,
    calls: Mutex<Vec<RemoteCallReport>>,
}

impl RemoteCallSink for ASink {
    fn started(&self, call: RemoteCallStart) {
        self.started.lock().unwrap().push(call);
    }

    fn output(&self, id: RemoteCallId, line: String) {
        self.lines.lock().unwrap().push((id, line));
    }

    fn report(&self, call: RemoteCallReport) {
        self.calls.lock().unwrap().push(call);
    }
}

impl ASink {
    fn reported(&self) -> Vec<RemoteCallReport> {
        self.calls.lock().unwrap().clone()
    }

    fn started_calls(&self) -> Vec<RemoteCallStart> {
        self.started.lock().unwrap().clone()
    }

    fn lines(&self) -> Vec<(RemoteCallId, String)> {
        self.lines.lock().unwrap().clone()
    }

    /// Waits, up to [`STEP_BUDGET`], until `line` has been told.
    async fn told_the_line(&self, line: &str) {
        let started = std::time::Instant::now();
        while !self.lines().iter().any(|(_, told)| told == line) && started.elapsed() < STEP_BUDGET
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// `target` seen through a recording shell, with the sink it reports to.
fn recorded(target: &InMemoryShell) -> (RecordedShell, Arc<ASink>) {
    let sink = Arc::new(ASink::default());
    let shell = RecordedShell::new(Arc::new(target.clone()), sink.clone());
    (shell, sink)
}

/// What a report must say, without its duration.
fn said(report: &RemoteCallReport) -> (String, String, RemoteCallOutcome, String) {
    (
        report.address.to_string(),
        report.command.clone(),
        report.outcome.clone(),
        report.stderr_tail.clone(),
    )
}

#[tokio::test]
async fn a_recorded_shell_reports_each_call_with_its_outcome() {
    // Given a target that answers one command, fails another, hangs on a third
    let target = InMemoryShell::new("remote-dev");
    target
        .answers("true", ExecOutput::succeeded(""))
        .answers(
            "git fetch --all",
            ExecOutput::exited(128, "fatal: could not read from remote repository\n"),
        )
        .hangs_on("sleep 3600");
    let (shell, sink) = recorded(&target);

    // When the three are run through the recording shell
    let _ = shell.exec(ExecRequest::new("true")).await;
    let fetched = shell.exec(ExecRequest::new("git fetch --all")).await;
    let _ = shell
        .exec(ExecRequest::new("sleep 3600").within(Duration::from_secs(5)))
        .await;

    // Then each call is reported in order, with how it ended, and the calls themselves are unchanged
    assert_eq!(
        fetched.map(|output| output.status),
        Ok(128),
        "a recorded call returns what the shell returned"
    );
    let on = "in-memory target remote-dev".to_string();
    assert_eq!(
        sink.reported().iter().map(said).collect::<Vec<_>>(),
        vec![
            (
                on.clone(),
                "true".to_string(),
                RemoteCallOutcome::Exited { code: 0 },
                String::new()
            ),
            (
                on.clone(),
                "git fetch --all".to_string(),
                RemoteCallOutcome::Exited { code: 128 },
                "fatal: could not read from remote repository".to_string()
            ),
            (
                on,
                "sleep 3600".to_string(),
                RemoteCallOutcome::TimedOut,
                String::new()
            ),
        ]
    );
}

#[tokio::test]
async fn a_call_to_an_unreachable_target_is_reported_unreachable_with_what_the_transport_said() {
    // Given a target nothing reaches
    let target = InMemoryShell::new("remote-dev");
    target.is_unreachable("Connection refused");
    let (shell, sink) = recorded(&target);

    // When a command is run through the recording shell
    let _ = shell.exec(ExecRequest::new("true")).await;

    // Then the call is reported unreachable, the stderr tail carrying the transport's words
    assert_eq!(
        sink.reported().iter().map(said).collect::<Vec<_>>(),
        vec![(
            "in-memory target remote-dev".to_string(),
            "true".to_string(),
            RemoteCallOutcome::Unreachable,
            "Connection refused".to_string()
        )]
    );
}

#[tokio::test]
async fn a_report_never_carries_a_credential() {
    // Given a command that clones from a URL with a password in it, and a target that echoes it
    let target = InMemoryShell::new("remote-dev");
    let clone = "git clone https://bot:s3cret-token@example.com/acme/repo.git /srv/repo";
    target.answers(
        clone,
        ExecOutput::exited(
            128,
            "fatal: unable to access 'https://bot:s3cret-token@example.com/acme/repo.git/'\n",
        ),
    );
    let (shell, sink) = recorded(&target);

    // When it is run through the recording shell
    let _ = shell.exec(ExecRequest::new(clone)).await;

    // Then neither the reported command nor its stderr tail holds the password
    let reports = sink.reported();
    assert_eq!(reports.len(), 1, "the call is reported");
    let shown = format!("{} | {}", reports[0].command, reports[0].stderr_tail);
    assert!(!shown.contains("s3cret-token"), "{shown}");
}

#[tokio::test]
async fn a_call_still_running_is_told_as_started_with_each_stderr_line_it_writes() {
    // Given a target whose clone prints a credential prompt and then waits forever
    let target = InMemoryShell::new("remote-big");
    target.complains_then_hangs(
        A_CLONE_WAITING_ON_A_CREDENTIAL,
        format!("Cloning into '/home/coder/.tddy/repos/widgets'...\n{THE_EXTERNAL_AUTH_PROMPT}\n"),
    );
    let (shell, sink) = recorded(&target);
    let shell = Arc::new(shell);

    // When the clone is run through the recording shell and is still running
    let running = tokio::spawn({
        let shell = shell.clone();
        async move {
            shell
                .exec(ExecRequest::new(A_CLONE_WAITING_ON_A_CREDENTIAL))
                .await
        }
    });
    sink.told_the_line(THE_EXTERNAL_AUTH_PROMPT).await;

    // Then the call was told as started, naming its target and its command
    let started = sink.started_calls();
    assert_eq!(
        started
            .iter()
            .map(|call| (call.address.to_string(), call.command.clone()))
            .collect::<Vec<_>>(),
        vec![(
            "in-memory target remote-big".to_string(),
            A_CLONE_WAITING_ON_A_CREDENTIAL.to_string()
        )]
    );
    // And each stderr line it wrote was told under that call's id, in order
    assert_eq!(
        sink.lines(),
        vec![
            (
                started[0].id,
                "Cloning into '/home/coder/.tddy/repos/widgets'...".to_string()
            ),
            (started[0].id, THE_EXTERNAL_AUTH_PROMPT.to_string()),
        ]
    );
    // And it is not reported as ended
    assert_eq!(sink.reported(), Vec::new());
    running.abort();
}

#[tokio::test]
async fn a_finished_call_is_reported_under_the_id_it_started_with_and_each_call_has_its_own() {
    // Given a target that answers two commands
    let target = InMemoryShell::new("remote-dev");
    target
        .answers("true", ExecOutput::succeeded(""))
        .answers("git fetch --all", ExecOutput::succeeded(""));
    let (shell, sink) = recorded(&target);

    // When both are run through the recording shell
    let _ = shell.exec(ExecRequest::new("true")).await;
    let _ = shell.exec(ExecRequest::new("git fetch --all")).await;

    // Then each report carries the id its start was told with
    let started_ids: Vec<RemoteCallId> = sink.started_calls().iter().map(|call| call.id).collect();
    let reported_ids: Vec<RemoteCallId> = sink.reported().iter().map(|call| call.id).collect();
    assert_eq!(reported_ids, started_ids);
    // And the two calls' ids differ, neither of them 0
    assert_eq!(started_ids.len(), 2, "both calls were told as started");
    assert_ne!(started_ids[0], started_ids[1]);
    assert!(
        !started_ids.contains(&RemoteCallId(0)),
        "an id is never 0: {started_ids:?}"
    );
}

#[tokio::test]
async fn a_told_stderr_line_never_carries_a_credential() {
    // Given a clone whose URL carries a password, and that echoes the URL on stderr before it hangs
    let target = InMemoryShell::new("remote-dev");
    let clone = "git clone https://bot:s3cret-token@example.com/acme/repo.git /srv/repo";
    target.complains_then_hangs(
        clone,
        "fatal: unable to access 'https://bot:s3cret-token@example.com/acme/repo.git/'\n",
    );
    let (shell, sink) = recorded(&target);
    let shell = Arc::new(shell);

    // When it is run through the recording shell
    let running = tokio::spawn({
        let shell = shell.clone();
        async move { shell.exec(ExecRequest::new(clone)).await }
    });
    let budget = std::time::Instant::now();
    while sink.lines().is_empty() && budget.elapsed() < STEP_BUDGET {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    running.abort();

    // Then the line was told, without the password
    let lines = sink.lines();
    assert_eq!(lines.len(), 1, "the line is told: {lines:?}");
    assert!(!lines[0].1.contains("s3cret-token"), "{lines:?}");
}

// ---------------------------------------------------------------------------------------------
// The interactive call (`#start-tab` 2/8): the PTY call that starts an agent is one recorded call,
// told as started when it is built and reported when its caller settles it.

#[test]
fn an_interactive_call_from_a_recorded_shell_is_told_as_started_with_its_command() {
    // Given
    let target = InMemoryShell::new("remote-dev");
    let (shell, sink) = recorded(&target);

    // When
    let (command, call) = shell.interactive_call("claude --session-id s-1");

    // Then — told as started, its client unchanged, and a call to settle
    assert_eq!(
        (
            sink.started_calls()
                .iter()
                .map(|started| (started.address.to_string(), started.command.clone()))
                .collect::<Vec<_>>(),
            command,
            call.is_some(),
        ),
        (
            vec![(
                target.address().to_string(),
                "claude --session-id s-1".to_string()
            )],
            target.interactive("claude --session-id s-1"),
            true,
        )
    );
}

#[test]
fn settling_an_interactive_call_reports_it_once_under_its_id_with_its_outcome() {
    // Given
    let target = InMemoryShell::new("remote-dev");
    let (shell, sink) = recorded(&target);
    let (_, call) = shell.interactive_call("claude --session-id s-1");

    // When
    call.expect("a recorded shell's interactive call")
        .settle(RemoteCallOutcome::Attached);

    // Then
    let started = sink.started_calls();
    assert_eq!(
        sink.reported()
            .iter()
            .map(|report| (report.id, said(report)))
            .collect::<Vec<_>>(),
        vec![(
            started[0].id,
            (
                target.address().to_string(),
                "claude --session-id s-1".to_string(),
                RemoteCallOutcome::Attached,
                String::new(),
            )
        )]
    );
}

#[test]
fn an_interactive_calls_recorded_command_never_carries_a_credential() {
    // Given
    let target = InMemoryShell::new("remote-dev");
    let (shell, sink) = recorded(&target);

    // When
    let _ = shell.interactive_call(
        "git clone https://bot:s3cret-token@example.com/acme/repo.git /srv/repo && claude",
    );

    // Then
    let shown = format!("{:?}", sink.started_calls());
    assert!(
        !shown.contains("s3cret-token") && shown.contains("example.com"),
        "{shown}"
    );
}

/// A session token the daemon hands an agent, as a launch command assigns it inside a login shell's
/// single-quoted command.
const A_SESSION_TOKEN: &str = "tok-7f3a9c-s3cret";

/// An API key an agent's spec passes on.
const AN_API_KEY: &str = "sk-ant-s3cret-key";

/// A launch command whose first 200 characters assign the token and the key, in the escaped form a
/// login shell's `-lc '…'` carries them.
fn a_launch_command_assigning_secrets() -> String {
    format!(
        "exec \"${{SHELL:-/bin/sh}}\" -lc 'exec env -i TDDY_REMOTE_SESSION_TOKEN='\\''{A_SESSION_TOKEN}'\\'' \
         ANTHROPIC_API_KEY={AN_API_KEY} claude --session-id s-1'"
    )
}

#[test]
fn an_interactive_calls_recorded_command_names_a_secret_variable_but_never_its_value() {
    // Given
    let target = InMemoryShell::new("remote-dev");
    let (shell, sink) = recorded(&target);

    // When
    let _ = shell.interactive_call(&a_launch_command_assigning_secrets());

    // Then
    let shown = format!("{:?}", sink.started_calls());
    assert_eq!(
        (
            shown.contains("TDDY_REMOTE_SESSION_TOKEN"),
            shown.contains(A_SESSION_TOKEN),
            shown.contains(AN_API_KEY),
        ),
        (true, false, false),
        "{shown}"
    );
}

#[tokio::test]
async fn a_reported_call_never_carries_a_secret_variables_value() {
    // Given a target that answers a command assigning a session token and an API key
    let target = InMemoryShell::new("remote-dev");
    let command = a_launch_command_assigning_secrets();
    target.answers(
        command.clone(),
        ExecOutput {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        },
    );
    let (shell, sink) = recorded(&target);

    // When
    shell
        .exec(ExecRequest::new(command))
        .await
        .expect("the command runs");

    // Then neither its start nor its report carries either value
    let shown = format!("{:?} {:?}", sink.started_calls(), sink.reported());
    assert!(
        !shown.contains(A_SESSION_TOKEN) && !shown.contains(AN_API_KEY),
        "{shown}"
    );
}

#[test]
fn an_unrecorded_shells_interactive_call_carries_no_call_to_settle() {
    // Given
    let target = InMemoryShell::new("remote-dev");

    // When
    let (command, call) = target.interactive_call("claude --session-id s-1");

    // Then
    assert_eq!(
        (command, call.is_none()),
        (target.interactive("claude --session-id s-1"), true)
    );
}
