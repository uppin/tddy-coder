//! `tddy-coder` started with LiveKit flags outside daemon mode.

mod common;

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const START_LIMIT: Duration = Duration::from_secs(20);

/// Kills the program on drop, so a failed assertion leaves none behind.
struct KillOnDrop(std::process::Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The session keeps its transcript whether or not the room can be joined: nothing listens at the address given here.
#[test]
fn a_coder_with_livekit_flags_starts_and_keeps_its_transcript() {
    // Given
    let dir = tempfile::tempdir().expect("a temporary directory");
    let (repo, _) = common::temp_dir_with_git_repo("livekit-start");
    let session = dir.path().join("session");
    let transcript = session.join("acp-transcript.jsonl");
    let early_stderr = dir.path().join("stderr.log");
    let program = tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_tddy-coder"));

    // When
    let child = Command::new(program)
        .current_dir(repo)
        .env(
            tddy_workspace_bins::git_stub::GIT_BIN_ENV,
            tddy_workspace_bins::git_stub::program(),
        )
        .args(["--agent", "stub", "--stdio", "--recipe", "tdd"])
        .args(["--prompt", "SKIP_QUESTIONS Build auth"])
        .arg("--session-dir")
        .arg(&session)
        .arg("--tddy-data-dir")
        .arg(dir.path())
        .args(["--livekit-url", "ws://127.0.0.1:9"])
        .args(["--livekit-room", "a-room", "--livekit-identity", "coder"])
        .args(["--livekit-token", "a-token"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&early_stderr).expect("create the stderr file"))
        .spawn()
        .expect("start tddy-coder");
    let mut child = KillOnDrop(child);

    // Then
    let deadline = Instant::now() + START_LIMIT;
    while !transcript.exists() {
        // The program moves its stderr into its log directory once it has one.
        let stderr = || {
            let late_stderr = session.join("logs").join("stdio_stderr.log");
            [&early_stderr, &late_stderr]
                .map(|path| std::fs::read_to_string(path).unwrap_or_default())
                .concat()
        };
        if let Some(status) = child.0.try_wait().expect("poll tddy-coder") {
            panic!("tddy-coder ended with {status}:\n{}", stderr());
        }
        assert!(
            Instant::now() < deadline,
            "no transcript within {START_LIMIT:?}:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
