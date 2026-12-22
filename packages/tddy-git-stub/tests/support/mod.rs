//! Runs a scenario against the stub in-process and renders it the way `record-goldens.sh` renders real
//! git, so the two transcripts compare byte for byte. Keep the rules in step with that script.

#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tddy_git_stub::{run, Context};

pub const FIXED_IDENTITY: &[(&str, &str)] = &[
    ("GIT_AUTHOR_NAME", "tddy"),
    ("GIT_AUTHOR_EMAIL", "tddy@example.com"),
    ("GIT_AUTHOR_DATE", "1700000000 +0000"),
    ("GIT_COMMITTER_NAME", "tddy"),
    ("GIT_COMMITTER_EMAIL", "tddy@example.com"),
    ("GIT_COMMITTER_DATE", "1700000000 +0000"),
];

pub fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn scenario(name: &str) -> String {
    fs::read_to_string(
        crate_dir()
            .join("tests/scenarios")
            .join(format!("{name}.txt")),
    )
    .unwrap()
}

pub fn golden(name: &str) -> String {
    fs::read_to_string(crate_dir().join("tests/golden").join(format!("{name}.out"))).unwrap()
}

/// One invocation's result.
pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run the stub once in `cwd` with `env`.
pub fn stub_git(cwd: &Path, env: &[(&str, &str)], args: &[&str]) -> Outcome {
    let stdout = Rc::new(RefCell::new(Vec::new()));
    let stderr = Rc::new(RefCell::new(Vec::new()));
    let (out, err) = (stdout.clone(), stderr.clone());
    let ctx = Context {
        cwd: cwd.to_path_buf(),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        stdout: Box::new(move |bytes| out.borrow_mut().extend_from_slice(bytes)),
        stderr: Box::new(move |bytes| err.borrow_mut().extend_from_slice(bytes)),
    };
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let code = run(&args, &ctx);
    let stdout = String::from_utf8(stdout.borrow().clone()).unwrap();
    let stderr = String::from_utf8(stderr.borrow().clone()).unwrap();
    Outcome {
        code,
        stdout,
        stderr,
    }
}

/// The transcript of `scenario` run against the stub in a fresh `$PARENT/repo`.
pub fn stub_transcript(scenario: &str) -> String {
    let parent_dir = tempfile::tempdir().unwrap();
    let parent = parent_dir.path().canonicalize().unwrap();
    let root = parent.join("repo");
    fs::create_dir(&root).unwrap();
    let home = parent.display().to_string();
    let mut env: Vec<(&str, &str)> = FIXED_IDENTITY.to_vec();
    env.push(("HOME", &home));
    let mut transcript = String::new();
    for line in scenario.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("> ") {
            let (file, text) = rest.split_once(' ').unwrap();
            fs::write(root.join(file), format!("{text}\n")).unwrap();
            continue;
        }
        let argv: Vec<&str> = line.split(' ').collect();
        let outcome = stub_git(&root, &env, &argv);
        transcript.push_str(&format!("$ git {line}\n"));
        let stdout = outcome.stdout.trim_end_matches('\n');
        let stdout = stdout
            .replace(&root.display().to_string(), "$ROOT")
            .replace(&parent.display().to_string(), "$PARENT");
        if !stdout.is_empty() {
            transcript.push_str(&format!("{stdout}\n"));
        }
        transcript.push_str(&format!("[exit {}]\n", outcome.code));
    }
    transcript
}
