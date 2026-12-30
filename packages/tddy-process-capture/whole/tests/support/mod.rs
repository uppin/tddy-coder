//! A stand-in process tree for capture tests: `sh` running one `cat` child, both held open on the
//! test's stdin pipe, so neither exits until the test drops it. No sleeps: the child's pid is read
//! from the shell's first stdout line.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use tddy_process_capture::api::{CaptureRequest, CaptureTrigger};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

/// A root process with one child, alive while this is held: both block reading the test's
/// stdin pipe, so dropping the tree closes it and reaps them — no sleeps, no strays.
pub struct StandInTree {
    pub root: Child,
    pub root_pid: u32,
    pub child_pid: u32,
}

impl StandInTree {
    pub async fn start() -> Self {
        // The pipe is duplicated to fd 3 first: dash hands a background job /dev/null as
        // its stdin even under an explicit `<&0` (that redirect names the very fd it
        // replaces), so `cat <&0 &` sees EOF at once and the tree is gone before the
        // capture; `<&3` names the duplicated pipe and survives on dash and bash alike.
        let mut root = Command::new("sh")
            .arg("-c")
            .arg("exec 3<&0; cat <&3 & echo $!; wait")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("spawn the stand-in tree");
        let root_pid = root.id().expect("the root has a pid");
        let stdout = root.stdout.take().expect("piped stdout");
        let mut line = String::new();
        BufReader::new(stdout)
            .read_line(&mut line)
            .await
            .expect("the shell names its child");
        let child_pid = line.trim().parse().expect("a pid");
        Self {
            root,
            root_pid,
            child_pid,
        }
    }
}

/// A capture of `root_pid` into `parent`, with a generous budget.
pub fn a_request(root_pid: u32, parent: &Path) -> CaptureRequest {
    CaptureRequest {
        root_pid,
        trigger: CaptureTrigger::StopGraceExpired,
        out_dir_parent: parent.to_path_buf(),
        budget: Duration::from_secs(20),
        tool_timeout: Duration::from_secs(10),
    }
}

/// The text of `file` in a capture directory.
pub fn read(dir: &Path, file: &str) -> String {
    let path: PathBuf = dir.join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
