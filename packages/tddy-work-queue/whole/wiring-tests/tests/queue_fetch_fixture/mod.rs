//! A queue clone whose `origin` is served by an upload-pack script, shared by the fetch tests.
//!
//! A checkout's `origin` is a real bare repository whose `remote.origin.uploadpack` names a script —
//! the program git runs to serve a fetch — so a remote that never answers, or one that reports how it
//! was started, needs no network. The never-answering script blocks on a FIFO the fixture releases on
//! drop. Each test binary uses a subset of it.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn git(dir: &Path, args: &[&str]) {
    let out = tddy_workspace_bins::git_stub::command()
        .current_dir(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "dev")
        .env("GIT_AUTHOR_EMAIL", "dev@example.com")
        .env("GIT_COMMITTER_NAME", "dev")
        .env("GIT_COMMITTER_EMAIL", "dev@example.com")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A queue clone whose `origin` is a real bare repository served by an upload-pack script.
pub struct AQueueClone {
    _root: tempfile::TempDir,
    pub clone: PathBuf,
    release: Option<PathBuf>,
}

impl AQueueClone {
    fn served_by(root: tempfile::TempDir, upload_pack: &str, release: Option<PathBuf>) -> Self {
        let origin = root.path().join("origin.git");
        let clone = root.path().join("clone");
        fs::create_dir_all(&origin).unwrap();
        fs::create_dir_all(&clone).unwrap();
        git(&origin, &["init", "--bare", "-q", "-b", "master"]);
        git(&clone, &["init", "-q", "-b", "master"]);
        git(&clone, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(
            &clone,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(
            &clone,
            &["push", "-q", "origin", "master", "master:feat/one"],
        );
        let script = root.path().join("upload-pack");
        tddy_sandbox_fixtures::executable_script::write_executable_script(
            &script,
            &format!("#!/bin/sh\n{upload_pack}\n"),
        );
        git(
            &clone,
            &[
                "config",
                "remote.origin.uploadpack",
                script.to_str().unwrap(),
            ],
        );
        Self {
            _root: root,
            clone,
            release,
        }
    }

    pub fn whose_origin_never_answers() -> Self {
        let root = tempfile::tempdir().unwrap();
        let fifo = root.path().join("release");
        assert!(Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        let upload_pack = format!("read _ < '{}'", fifo.display());
        Self::served_by(root, &upload_pack, Some(fifo))
    }

    /// An `origin` that writes the `GIT_SSH_COMMAND` it was started with to a file, then refuses.
    pub fn whose_origin_reports_its_ssh_command() -> (Self, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let report = root.path().join("ssh-command");
        let upload_pack = format!("echo \"$GIT_SSH_COMMAND\" > '{}'\nexit 1", report.display());
        (Self::served_by(root, &upload_pack, None), report)
    }
}

impl Drop for AQueueClone {
    fn drop(&mut self) {
        if let Some(fifo) = &self.release {
            // Read-write, so the open never waits; closing it hands a blocked reader its EOF.
            let _ = fs::OpenOptions::new().read(true).write(true).open(fifo);
        }
    }
}
