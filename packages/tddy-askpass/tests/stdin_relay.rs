//! The helper as `ssh-add` runs it once the key loader owns the passphrase (`#key-unlock` 1/7):
//! the loader writes the passphrase to the helper's stdin, and the helper prints that one line
//! for `ssh-add`. It asks nobody, holds no secret, and reaches no network.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-agent-key-loader-prd.md

use std::io::Write;
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};

const HELPER: &str = env!("CARGO_BIN_EXE_tddy-askpass");
const SECRET: &str = "correct horse battery staple";
const KEY_PROMPT: &str = "Enter passphrase for /home/ada/.ssh/id_ed25519: ";

/// Run the helper the way `ssh-add` does — `ssh-add`'s question as `$1` — with `stdin` on its
/// stdin and `env` as its only environment.
fn run_helper(stdin: &str, env: &[(&str, &str)]) -> Output {
    let mut helper = Command::new(HELPER)
        .arg(KEY_PROMPT)
        .env_clear()
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the helper starts");
    helper
        .stdin
        .take()
        .expect("the helper's stdin")
        .write_all(stdin.as_bytes())
        .expect("the passphrase is written");
    helper.wait_with_output().expect("the helper exits")
}

#[test]
fn prints_the_line_it_reads_and_relays_the_question_to_stderr() {
    // Given the loader writing the passphrase and its newline to the helper's stdin

    // When ssh-add runs the helper with its question
    let ran = run_helper(&format!("{SECRET}\n"), &[]);

    // Then the passphrase is printed for ssh-add, and the question — not the answer — goes to
    // stderr, where the loader reads why a load failed
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), format!("{SECRET}\n"));
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(stderr.contains(KEY_PROMPT.trim()), "{stderr}");
    assert!(!stderr.contains(SECRET), "{stderr}");
}

#[test]
fn reads_no_url_and_opens_no_connection() {
    // Given a listener standing where the old loopback route would be, named in the environment
    // the helper used to read
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    listener
        .set_nonblocking(true)
        .expect("the listener does not block");
    let url = format!("http://{}", listener.local_addr().expect("its address"));

    // When the helper runs with a passphrase on its stdin
    let ran = run_helper(
        &format!("{SECRET}\n"),
        &[
            ("TDDY_ASKPASS_URL", &url),
            ("TDDY_ASKPASS_TOKEN", "a-token"),
        ],
    );

    // Then it answered from its stdin, and nothing ever connected to the listener
    assert_eq!(String::from_utf8_lossy(&ran.stdout), format!("{SECRET}\n"));
    assert!(listener.accept().is_err(), "the helper connected to {url}");
}
