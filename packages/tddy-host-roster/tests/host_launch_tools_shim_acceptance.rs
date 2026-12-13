//! The target `tddy-tools` shim (#host-launch 4/5), run under bash: `send` and
//! `monitor` keep the Desktop contract over the hook log and the worktree message
//! file. Feature: docs/dev/1-WIP/2026-12-13-host-launch-tools-shim-prd.md

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use pretty_assertions::assert_eq;
use tddy_host_roster::tddy_tools_shim;

/// One installed shim in a scratch target home, with its worktree paths.
struct ShimWorld {
    _dir: tempfile::TempDir,
    shim: PathBuf,
    hook_log: PathBuf,
    messages: PathBuf,
}

fn a_shim_world() -> ShimWorld {
    let dir = tempfile::tempdir().expect("a scratch target");
    let worktree = dir.path().join("worktree");
    std::fs::create_dir_all(worktree.join(".tddy")).expect("the worktree .tddy dir");
    let hook_log = worktree.join(".tddy/hooks.log");
    let messages = worktree.join(".tddy/messages.jsonl");
    let shim = dir.path().join("tddy-tools");
    let script = tddy_tools_shim(
        "hook-token-1",
        &hook_log.to_string_lossy(),
        &messages.to_string_lossy(),
    );
    std::fs::write(&shim, script).expect("the shim is written");
    ShimWorld {
        _dir: dir,
        shim,
        hook_log,
        messages,
    }
}

fn run(world: &ShimWorld, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut command = Command::new("bash");
    command
        .arg(&world.shim)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the shim runs");
    if let Some(stdin) = stdin {
        child
            .stdin
            .as_mut()
            .expect("stdin is piped")
            .write_all(stdin.as_bytes())
            .expect("stdin is written");
    }
    let output = child.wait_with_output().expect("the shim finishes");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn hook_lines(world: &ShimWorld) -> Vec<String> {
    std::fs::read_to_string(&world.hook_log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn send_prints_the_desktop_answer_and_appends_the_message_event_to_the_hook_log() {
    // Given an installed shim
    let world = a_shim_world();

    // When the agent sends a message to its orchestrator
    let (code, stdout, _stderr) = run(
        &world,
        &["send", "--to", "orchestrator-1", "green is done"],
        None,
    );

    // Then it prints one JSON answer naming the recipient and a message id, and the
    // hook log holds the message event with the text and recipient in its payload
    assert_eq!(code, 0);
    let answer: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("the answer is one JSON line");
    assert_eq!(answer["to_session_id"], "orchestrator-1");
    assert!(answer["message_id"].as_str().is_some_and(|id| !id.is_empty()), "{answer}");
    assert!(answer["sent_at_unix_ms"].as_u64().is_some(), "{answer}");
    let lines = hook_lines(&world);
    assert_eq!(lines.len(), 1);
    let fields: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(fields[0], "TddyMessage");
    assert_eq!(fields[1], "hook-token-1");
    let payload: serde_json::Value = serde_json::from_str(fields[2]).expect("the payload is JSON");
    assert_eq!(payload["text"], "green is done");
    assert_eq!(payload["to_session_id"], "orchestrator-1");
}

#[test]
fn send_reads_the_text_from_stdin_for_a_dash_and_records_a_reply() {
    // Given an installed shim
    let world = a_shim_world();

    // When the agent answers a message, text on stdin
    let (code, _stdout, _stderr) = run(
        &world,
        &["send", "--to", "orchestrator-1", "--reply-to", "m-9", "-"],
        Some("the answer\n"),
    );

    // Then the hook payload carries the stdin text and the reply link
    assert_eq!(code, 0);
    let lines = hook_lines(&world);
    let payload: serde_json::Value =
        serde_json::from_str(lines[0].split('\t').nth(2).expect("a payload")).expect("JSON");
    assert_eq!(payload["text"], "the answer");
    assert_eq!(payload["reply_to"], "m-9");
}

#[test]
fn send_without_a_recipient_exits_non_zero_and_says_why_on_stderr() {
    // Given an installed shim
    let world = a_shim_world();

    // When send is called with no --to
    let (code, _stdout, stderr) = run(&world, &["send", "hello"], None);

    // Then it refuses, on stderr, and writes nothing to the hook log
    assert_ne!(code, 0);
    assert!(stderr.contains("--to"), "{stderr}");
    assert!(hook_lines(&world).is_empty());
}

#[test]
fn send_refuses_a_message_over_the_desktop_size_limit() {
    // Given a message over 8 KiB
    let world = a_shim_world();
    let big = "x".repeat(8193);

    // When it is sent
    let (code, _stdout, stderr) = run(&world, &["send", "--to", "orchestrator-1", &big], None);

    // Then it is refused and nothing reaches the hook log
    assert_ne!(code, 0);
    assert!(!stderr.is_empty(), "the refusal says why");
    assert!(hook_lines(&world).is_empty());
}

#[test]
fn monitor_once_prints_each_new_message_line_once_in_order() {
    // Given two messages delivered to the worktree file
    let world = a_shim_world();
    std::fs::write(
        &world.messages,
        "{\"type\":\"message\",\"message_id\":\"m-1\",\"text\":\"first\"}\n\
         {\"type\":\"message\",\"message_id\":\"m-2\",\"text\":\"second\"}\n",
    )
    .expect("the messages are delivered");

    // When the agent monitors once, then again with nothing new
    let (code, first_run, _stderr) = run(&world, &["monitor", "--once"], None);
    let (_code2, second_run, _stderr2) = run(&world, &["monitor", "--once"], None);

    // Then the lines came out verbatim, in order, and only once
    assert_eq!(code, 0);
    assert!(first_run.contains("\"m-1\""), "{first_run}");
    assert!(first_run.contains("\"m-2\""), "{first_run}");
    assert!(first_run.find("m-1") < first_run.find("m-2"), "{first_run}");
    assert_eq!(second_run, "");
}

#[test]
fn an_unsupported_subcommand_fails_naming_that_it_is_not_on_a_target() {
    // Given an installed shim
    let world = a_shim_world();

    // When a Desktop subcommand the target does not carry is asked for
    let (code, _stdout, stderr) = run(&world, &["frobnicate"], None);

    // Then it fails saying so, instead of guessing
    assert_ne!(code, 0);
    assert!(stderr.contains("not available on a target"), "{stderr}");
}

// The shim is a file an install places; Path is used by the world helper above.
#[allow(dead_code)]
fn _path_marker(_: &Path) {}
