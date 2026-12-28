//! A host with Bazel caches in a temporary home, and stand-ins on `PATH` for the programs
//! `bazel_cache_gc.sh` asks: `ps` answers from `procs/<pid>`, `bazel` ends the server it is told to
//! stop unless `busy` is there, `df` reports the free space a test sets.
#![allow(dead_code)] // each test binary uses its own part of the host

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

pub const MINUTE: Duration = Duration::from_secs(60);
pub const HOUR: Duration = Duration::from_secs(60 * 60);

const FAKE_PS: &str = r#"#!/bin/sh
for pid in "$@"; do :; done
cat "$FAKE_HOST/procs/$pid" 2>/dev/null
"#;

const FAKE_BAZEL: &str = r#"#!/bin/sh
echo "$*" >> "$FAKE_HOST/bazel-calls"
[ ! -e "$FAKE_HOST/busy" ] || exit 9
rm -f "$FAKE_HOST"/procs/*
"#;

const FAKE_DF: &str = r#"#!/bin/sh
echo "Filesystem 1024-blocks Used Available Capacity Mounted"
echo "/dev/fake 0 0 $(cat "$FAKE_HOST/free-kb") 0% /"
"#;

const FAKE_SLEEP: &str = r#"#!/bin/sh
echo "$1" > "$FAKE_HOST/slept"
kill "$PPID"
"#;

pub struct ABazelHost {
    dir: tempfile::TempDir,
    env: Vec<(String, String)>,
}

impl ABazelHost {
    pub fn new() -> Self {
        let host = Self {
            dir: tempfile::tempdir().expect("a temporary host"),
            env: Vec::new(),
        };
        for dir in ["home", "bin", "procs", "worktrees"] {
            std::fs::create_dir(host.root().join(dir)).expect("a host directory");
        }
        for (name, body) in [("ps", FAKE_PS), ("bazel", FAKE_BAZEL), ("df", FAKE_DF)] {
            host.a_program(name, body);
        }
        host.with_free_disk_gb(500)
    }

    /// The host's directory, resolved: Bazel records resolved paths, and macOS's `/tmp` is a link.
    pub fn root(&self) -> PathBuf {
        self.dir
            .path()
            .canonicalize()
            .expect("the host's directory")
    }

    pub fn home(&self) -> PathBuf {
        self.root().join("home")
    }

    pub fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.to_string(), value.to_string()));
        self
    }

    pub fn with_free_disk_gb(self, gb: u64) -> Self {
        std::fs::write(self.root().join("free-kb"), (gb * 1024 * 1024).to_string())
            .expect("the free space");
        self
    }

    fn a_program(&self, name: &str, body: &str) {
        let path = self.root().join("bin").join(name);
        std::fs::write(&path, body).expect("a stand-in");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("an executable stand-in");
    }

    pub fn a_worktree(&self, name: &str) -> PathBuf {
        let worktree = self.a_removed_worktree(name);
        std::fs::create_dir(&worktree).expect("a worktree");
        worktree
    }

    /// The path of a worktree that is not there any more.
    pub fn a_removed_worktree(&self, name: &str) -> PathBuf {
        self.root().join("worktrees").join(name)
    }

    fn output_user_root(&self) -> PathBuf {
        let caches = if cfg!(target_os = "macos") {
            "Library/Caches/bazel"
        } else {
            ".cache/bazel"
        };
        self.home().join(caches).join("_bazel_dev")
    }

    /// The output base Bazel would have made for `worktree`.
    pub fn an_output_base_of(&self, worktree: &Path) -> PathBuf {
        let name = worktree.file_name().unwrap().to_str().unwrap();
        let base = self.output_user_root().join(format!("md5-of-{name}"));
        std::fs::create_dir_all(base.join("execroot/out")).expect("an execroot");
        std::fs::create_dir_all(base.join("server")).expect("a server directory");
        std::fs::write(base.join("execroot/out/lib.rlib"), "built").expect("an output");
        std::fs::write(
            base.join("DO_NOT_BUILD_HERE"),
            worktree.to_str().unwrap().as_bytes(),
        )
        .expect("the workspace marker");
        base
    }

    pub fn a_bazel_server_on(&self, base: &Path, pid: u32) {
        let command = format!(
            "bazel(worktree) --max_idle_secs=10800 --output_base={} --workspace_directory=/w",
            base.display()
        );
        self.a_server_pid_reused_by(base, pid, &command);
    }

    pub fn a_busy_bazel_server_on(&self, base: &Path, pid: u32) {
        self.a_bazel_server_on(base, pid);
        std::fs::write(self.root().join("busy"), "").expect("a held lock");
    }

    /// `base`'s pid file names `pid`, which runs `command`.
    pub fn a_server_pid_reused_by(&self, base: &Path, pid: u32, command: &str) {
        std::fs::write(base.join("server/server.pid.txt"), pid.to_string()).expect("a pid file");
        std::fs::write(self.root().join("procs").join(pid.to_string()), command)
            .expect("a process");
    }

    pub fn a_read_only_directory_in(&self, base: &Path) {
        std::fs::set_permissions(
            base.join("execroot/out"),
            std::fs::Permissions::from_mode(0o555),
        )
        .expect("a read-only directory");
    }

    pub fn an_interrupted_deletion_of(&self, base: &Path) {
        let name = base.file_name().unwrap().to_str().unwrap();
        std::fs::rename(base, base.with_file_name(format!("{name}.tddy-expunged.1")))
            .expect("the renamed output base");
    }

    /// The names of what is left in the output user root.
    pub fn output_bases_on_disk(&self) -> Vec<String> {
        std::fs::read_dir(self.output_user_root())
            .expect("the output user root")
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    pub fn a_file(&self, path_in_home: &str) -> PathBuf {
        let path = self.home().join(path_in_home);
        std::fs::create_dir_all(path.parent().unwrap()).expect("a directory");
        std::fs::write(&path, "contents").expect("a file");
        path
    }

    pub fn an_old_file(&self, path_in_home: &str, unused_for: Duration) -> PathBuf {
        let path = self.a_file(path_in_home);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_modified(SystemTime::now() - unused_for))
            .expect("the file's age");
        path
    }

    /// An entry of the shared disk cache, last used `unused_for` ago.
    pub fn a_disk_cache_entry(&self, path: &str, unused_for: Duration) -> PathBuf {
        for half in ["ac", "cas"] {
            std::fs::create_dir_all(self.home().join(".cache/bazel-disk-cache").join(half))
                .expect("a disk cache");
        }
        self.an_old_file(&format!(".cache/bazel-disk-cache/{path}"), unused_for)
    }

    /// A disk-cache entry that takes `megabytes` on disk, last used `unused_for` ago.
    pub fn a_disk_cache_entry_of(
        &self,
        path: &str,
        megabytes: usize,
        unused_for: Duration,
    ) -> PathBuf {
        let entry = self.a_disk_cache_entry(path, unused_for);
        let last_used = std::fs::metadata(&entry)
            .and_then(|metadata| metadata.modified())
            .expect("the entry's last use");
        std::fs::write(&entry, vec![1; megabytes * 1024 * 1024]).expect("the entry's content");
        std::fs::File::options()
            .write(true)
            .open(&entry)
            .and_then(|file| file.set_modified(last_used))
            .expect("the entry's last use, kept");
        entry
    }

    pub fn bazel_calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.root().join("bazel-calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Run the script with `args` on this host.
    pub fn gc(&self, args: &[&str]) -> ScriptRun {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bazel_cache_gc.sh");
        let output = Command::new("/bin/sh")
            .arg(script)
            .args(args)
            .env_clear()
            .env("HOME", self.home())
            .env("FAKE_HOST", self.root())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.root().join("bin").display()),
            )
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .output()
            .expect("the script runs");
        ScriptRun(output)
    }

    /// Run `watch` until it first waits, and say for how many seconds it meant to.
    pub fn watch_until_its_first_wait(&self) -> String {
        self.a_program("sleep", FAKE_SLEEP);
        self.gc(&["watch"]);
        std::fs::read_to_string(self.root().join("slept"))
            .expect("the watch waits")
            .trim()
            .to_string()
    }
}

pub struct ScriptRun(Output);

impl ScriptRun {
    /// What the script printed, having exited zero.
    pub fn succeeded(self) -> String {
        let stderr = String::from_utf8_lossy(&self.0.stderr);
        assert!(self.0.status.success(), "the script failed: {stderr}");
        String::from_utf8(self.0.stdout).expect("UTF-8 output")
    }

    /// The script's complaint, having exited non-zero.
    pub fn failed(self) -> String {
        assert!(!self.0.status.success(), "the script was expected to fail");
        String::from_utf8(self.0.stderr).expect("UTF-8 complaint")
    }
}
