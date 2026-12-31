//! A kept pane (`remain_on_exit`) ends only once the terminal has read everything its agent
//! printed, and its pid is the agent's own.
//!
//! tmux closes a pane on its process's exit without reading what is left in the terminal, so the
//! last lines of an agent that exits right after printing them were lost. The tests hold tmux still
//! (`SIGSTOP` on its private server), so "the terminal has not read it yet" lasts as long as they
//! need it to.
//!
//! A private tmux server per test (`TMUX_TMPDIR`), as the current OS user. The tests set the
//! process-wide `TMUX_TMPDIR`, so they hold one lock for their whole run.

#[path = "support/own_user_processes.rs"]
mod own_user_processes;

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use tddy_cli_sessions::process_start::live_process_start;
use tddy_cli_sessions::tmux::{
    capture_final_screen, kill_tmux_session, pane_pid, pane_state, AgentTmuxStart, PaneState,
};
use tddy_testing_commons::stub_scripts::write_executable_script;
use tddy_testing_commons::wait::eventually;

const TMUX_SESSION: &str = "agent";
const BANNER: &str = "resume with: warp --resume tok-123";

/// How long anything here is waited for; reaching it is a failure.
const OBSERVE: Duration = Duration::from_secs(10);

/// `TMUX_TMPDIR` is process-wide.
static TMUX_ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A private tmux server, and the directory its agent runs in.
struct KeptPane {
    dir: tempfile::TempDir,
}

/// Holds the tmux server still until dropped, so nothing the pane prints is read.
struct HeldTmux {
    server: libc::pid_t,
}

impl HeldTmux {
    fn send(&self, signal: libc::c_int) {
        // SAFETY: a plain signal to the tmux server this test started.
        assert_eq!(unsafe { libc::kill(self.server, signal) }, 0);
    }
}

impl Drop for HeldTmux {
    fn drop(&mut self) {
        self.send(libc::SIGCONT);
    }
}

impl KeptPane {
    fn on_a_private_tmux() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("TMUX_TMPDIR", dir.path());
        std::env::remove_var("TMUX");
        std::env::remove_var("TDDY_TMUX_BINARY");
        own_user_processes::install();
        Self { dir }
    }

    /// Start `script` as the agent of a kept pane; the pid the start names as the agent's.
    async fn running(&self, script: &str) -> u32 {
        AgentTmuxStart {
            fs: tddy_fs_testing::disk_fs(),
            os_user: &this_os_user(),
            name: TMUX_SESSION,
            worktree: self.dir.path(),
            session_dir: self.dir.path(),
            env: &[],
            argv: &["/bin/sh".to_string(), "-c".to_string(), script.to_string()],
            remain_on_exit: true,
        }
        .start(None)
        .await
        .expect("the agent starts")
    }

    /// Another session on the server, so it does not exit with the agent's session and can still be
    /// asked about it.
    fn stays_up(&self) {
        let started = Command::new("tmux")
            .args(["new-session", "-d", "-s", "bystander", "sleep 300"])
            .status()
            .expect("tmux runs");
        assert!(started.success());
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// `format` of the agent's pane, as tmux prints it.
    fn read(&self, format: &str) -> String {
        let pane = format!("={TMUX_SESSION}:");
        let out = Command::new("tmux")
            .args(["display-message", "-p", "-t", &pane, format])
            .output()
            .expect("tmux runs");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The process tmux itself watches: the pane ends when it does.
    fn pane_process(&self) -> u32 {
        self.read("#{pane_pid}").parse().expect("a pane pid")
    }

    fn hold_tmux(&self) -> HeldTmux {
        let held = HeldTmux {
            server: self.read("#{pid}").parse().expect("the tmux server's pid"),
        };
        held.send(libc::SIGSTOP);
        held
    }
}

impl Drop for KeptPane {
    fn drop(&mut self) {
        let _ = Command::new("tmux").arg("kill-server").output();
        std::env::remove_var("TDDY_TMUX_BINARY");
        std::env::remove_var("TMUX_TMPDIR");
    }
}

fn this_os_user() -> String {
    std::env::var("USER").expect("USER names the OS user running the test")
}

/// An agent that says it is up, then prints its banner and exits once `go` exists.
fn an_agent_printing_its_banner_after(go: &std::path::Path) -> String {
    format!(
        "until [ -e '{}' ]; do sleep 0.02; done; echo '{BANNER}'",
        go.display()
    )
}

async fn until_gone(pid: u32) {
    eventually("the agent to be gone", OBSERVE, || {
        live_process_start(pid)
            .is_none()
            .then_some(())
            .ok_or_else(|| format!("pid {pid} is still running"))
    })
    .await;
}

/// Until `pane`, whose processes are all of its own group, reads the terminal's answer: the state it
/// stays in until tmux has caught up.
async fn until_waiting_for_the_terminal(pane: u32) {
    eventually("the pane to wait for the terminal", OBSERVE, || {
        let reading = Command::new("pgrep")
            .args(["-g", &pane.to_string(), "-x", "dd"])
            .output()
            .expect("pgrep runs");
        reading
            .status
            .success()
            .then_some(())
            .ok_or_else(|| match live_process_start(pane) {
                Some(_) => "the pane's process reads nothing yet".to_string(),
                None => "the pane's process ended without waiting".to_string(),
            })
    })
    .await;
}

async fn until_the_pane_is_dead() {
    eventually("the pane to be dead", OBSERVE, || {
        match pane_state(&this_os_user(), TMUX_SESSION) {
            Ok(PaneState::Exited) => Ok(()),
            other => Err(format!("{other:?}")),
        }
    })
    .await;
}

#[tokio::test]
async fn a_kept_pane_ends_only_after_the_terminal_read_the_agents_last_line() {
    let _env = TMUX_ENV.lock().await;
    // Given an agent about to print its last line, in a terminal that reads nothing
    let kept = KeptPane::on_a_private_tmux();
    let agent = kept
        .running(&an_agent_printing_its_banner_after(&kept.file("go")))
        .await;
    let pane = kept.pane_process();
    let held = kept.hold_tmux();

    // When it prints the line and exits
    std::fs::write(kept.file("go"), "").unwrap();
    until_gone(agent).await;

    // Then the pane stays until the terminal has read it, and ends with the line on its screen
    until_waiting_for_the_terminal(pane).await;
    drop(held);
    until_the_pane_is_dead().await;
    let screen = capture_final_screen(&this_os_user(), TMUX_SESSION).unwrap();
    assert!(screen.contains(BANNER), "{screen:?}");
}

#[tokio::test]
async fn a_killed_agent_is_dead_while_its_pane_still_waits_for_the_terminal() {
    let _env = TMUX_ENV.lock().await;
    // Given a running agent, in a terminal that reads nothing
    let kept = KeptPane::on_a_private_tmux();
    let agent = kept.running("exec sleep 300").await;
    let pane = kept.pane_process();
    let held = kept.hold_tmux();

    // When the agent's pid is killed
    // SAFETY: a plain signal to the agent this test started.
    assert_eq!(
        unsafe { libc::kill(agent as libc::pid_t, libc::SIGKILL) },
        0
    );

    // Then the pane waits, and the pid that stands for the agent is dead
    until_waiting_for_the_terminal(pane).await;
    assert_eq!(live_process_start(agent), None);
    assert!(live_process_start(pane).is_some());

    // And the pane ends once the terminal reads again
    drop(held);
    until_the_pane_is_dead().await;
}

#[tokio::test]
async fn the_pid_of_a_kept_pane_is_the_agents_own() {
    let _env = TMUX_ENV.lock().await;
    // Given
    let kept = KeptPane::on_a_private_tmux();
    let said = kept.file("agent.pid");

    // When an agent starts that writes down its own pid
    let started = kept
        .running(&format!(
            "echo $$ > '{0}.part'; mv '{0}.part' '{0}'; exec sleep 300",
            said.display()
        ))
        .await;

    // Then the start, and every later reading of the pane, names that process
    let own: u32 = eventually("the agent to write its pid", OBSERVE, || {
        std::fs::read_to_string(&said).map_err(|e| e.to_string())
    })
    .await
    .trim()
    .parse()
    .unwrap();
    assert_eq!(
        (started, pane_pid(&this_os_user(), TMUX_SESSION).unwrap()),
        (own, own)
    );
}

#[tokio::test]
async fn ending_the_tmux_session_hangs_up_on_the_agent_of_a_kept_pane() {
    let _env = TMUX_ENV.lock().await;
    // Given
    let kept = KeptPane::on_a_private_tmux();
    let agent = kept.running("exec sleep 300").await;

    // When
    kill_tmux_session(&this_os_user(), TMUX_SESSION).unwrap();

    // Then
    until_gone(agent).await;
}

#[tokio::test]
async fn a_kept_pane_whose_agent_never_started_is_a_failed_start() {
    let _env = TMUX_ENV.lock().await;
    // Given a tmux that refuses the pane's record of which process its agent is
    let kept = KeptPane::on_a_private_tmux();
    kept.stays_up();
    let tmux = kept.file("tmux-refusing-pane-options");
    write_executable_script(
        &tmux,
        "#!/bin/sh\ncase \"$*\" in \"set-option -p \"*) exit 1 ;; esac\nexec tmux \"$@\"\n",
    );
    std::env::set_var("TDDY_TMUX_BINARY", &tmux);

    // When
    let started = AgentTmuxStart {
        fs: tddy_fs_testing::disk_fs(),
        os_user: &this_os_user(),
        name: TMUX_SESSION,
        worktree: kept.dir.path(),
        session_dir: kept.dir.path(),
        env: &[],
        argv: &["/bin/sleep".to_string(), "300".to_string()],
        remain_on_exit: true,
    }
    .start(None)
    .await;

    // Then it is refused, and no tmux session is left behind
    assert!(started.is_err(), "{started:?}");
    assert_eq!(
        pane_state(&this_os_user(), TMUX_SESSION).unwrap(),
        PaneState::SessionGone
    );
}
