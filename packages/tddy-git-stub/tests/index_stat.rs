//! The stat an index entry carries: what a reader that trusts stat — real git, and libgit2
//! through cargo — sees when it reads a repository the stub wrote. An index never says a file
//! it does not hold still carries the stat of what is on disk in its place. The first two tests
//! read the index bytes; the third asks real git itself, the one witness the stub cannot be.

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use support::{stub_git, FIXED_IDENTITY};
use tddy_workspace_bins::git_stub::{real_git_interop, GIT_BIN_ENV};

/// The moment the work file's content was hashed, pinned in the past: no wall clock and no
/// second boundary decides whether a reader trusts the entry's stat.
const HASHED_AT: u64 = 1_700_000_000;
/// The moment the work file's content was changed to the same size, pinned later than
/// [`HASHED_AT`] and still far in every index file's own past.
const CHANGED_AT: u64 = 1_700_000_060;

fn pinned(unix_seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(unix_seconds)
}

/// A repository with two committed, clean tracked files: `src/lib.rs` and `README.md`.
struct ACommittedWorktree {
    _parent: tempfile::TempDir,
    root: PathBuf,
    env: Vec<(String, String)>,
}

fn a_committed_worktree() -> ACommittedWorktree {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("repo");
    fs::create_dir(&root).unwrap();
    let mut env: Vec<(String, String)> = FIXED_IDENTITY
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    env.push(("HOME".to_string(), parent.path().display().to_string()));
    git(&root, &env, &["init", "-b", "master"]);
    fs::write(root.join("README.md"), "# the repo\n").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "pub fn answer() -> u8 { 42 }\n").unwrap();
    pin_mtime(&root.join("src/lib.rs"), pinned(HASHED_AT));
    git(&root, &env, &["add", "."]);
    git(&root, &env, &["commit", "-m", "start the work"]);
    ACommittedWorktree {
        _parent: parent,
        root,
        env,
    }
}

/// Pins `path`'s mtime, so a change of content is told apart from the entry's stat by the
/// pinned moments alone, never by the wall clock the test runs against.
fn pin_mtime(path: &Path, when: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .expect("the file opens")
        .set_modified(when)
        .expect("the mtime is pinned");
}

impl ACommittedWorktree {
    fn git(&self, args: &[&str]) {
        git(&self.root, &self.env, args);
    }

    fn index_bytes(&self) -> Vec<u8> {
        fs::read(self.root.join(".git/index")).expect("the index is written")
    }
}

fn git(dir: &Path, env: &[(String, String)], args: &[&str]) {
    let pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let outcome = stub_git(dir, &pairs, args);
    assert_eq!(
        outcome.code,
        0,
        "git {args:?} failed: {}",
        outcome.stderr.trim()
    );
}

/// The stat of the file on disk, as the index records it: mtime seconds, mtime nanoseconds,
/// size, inode.
fn the_file_stat(path: &Path) -> (u32, u32, u32, u32) {
    let meta = fs::metadata(path).expect("the file is on disk");
    (
        meta.mtime() as u32,
        meta.mtime_nsec() as u32,
        meta.len() as u32,
        meta.ino() as u32,
    )
}

/// The stat of `path`'s entry in the binary v2 index the stub writes: mtime seconds, mtime
/// nanoseconds, size, inode.
fn the_recorded_stat(index: &[u8], path: &str) -> (u32, u32, u32, u32) {
    let word = |at: usize| -> u32 {
        u32::from_be_bytes(
            index[at..at + 4]
                .try_into()
                .expect("the index is long enough"),
        )
    };
    assert_eq!(&index[0..4], b"DIRC", "the stub writes a binary index");
    assert_eq!(word(4), 2, "the stub writes a version 2 index");
    let count = word(8) as usize;
    let mut at = 12;
    for _ in 0..count {
        let flags = u16::from_be_bytes(
            index[at + 60..at + 62]
                .try_into()
                .expect("the entry is long enough"),
        );
        let name_len = (flags & 0x0FFF) as usize;
        let name = &index[at + 62..at + 62 + name_len];
        if name == path.as_bytes() {
            return (word(at + 8), word(at + 12), word(at + 36), word(at + 20));
        }
        at += (62 + name_len + 8) / 8 * 8;
    }
    panic!("{path} is not in the index");
}

#[test]
fn an_index_save_that_keeps_an_entry_keeps_the_stat_of_the_content_it_hashes() {
    // Given a committed file whose stat its entry recorded, and the file changed on disk since
    let worktree = a_committed_worktree();
    let hashed = the_file_stat(&worktree.root.join("src/lib.rs"));
    fs::write(worktree.root.join("src/lib.rs"), "changed\n").unwrap();

    // When an index save keeps the entry: another tracked file is renamed
    worktree.git(&["mv", "README.md", "GUIDE.md"]);

    // Then the kept entry still carries the stat of the content it hashes, never the changed
    // file's — a reader that trusts stat must still see the file as suspect
    assert_eq!(
        the_recorded_stat(&worktree.index_bytes(), "src/lib.rs"),
        hashed
    );
}

#[test]
fn an_entry_whose_content_is_restaged_carries_the_stat_of_what_it_now_hashes() {
    // Given a committed file changed on disk
    let worktree = a_committed_worktree();
    fs::write(worktree.root.join("src/lib.rs"), "changed\n").unwrap();

    // When the change is staged
    worktree.git(&["add", "src/lib.rs"]);

    // Then the entry carries the stat of the file it now hashes
    let on_disk = the_file_stat(&worktree.root.join("src/lib.rs"));
    assert_eq!(
        the_recorded_stat(&worktree.index_bytes(), "src/lib.rs"),
        on_disk
    );
}

#[test]
fn real_git_still_sees_a_file_whose_content_changed_after_an_index_save_kept_its_entry() {
    // Given a committed tracked file whose content was changed to the same size at a pinned
    // later moment, so its size still matches what the entry hashes and only the pinned mtime
    // tells the two apart
    let worktree = a_committed_worktree();
    fs::write(
        worktree.root.join("src/lib.rs"),
        "pub fn answer() -> u8 { 00 }\n",
    )
    .unwrap();
    pin_mtime(&worktree.root.join("src/lib.rs"), pinned(CHANGED_AT));

    // When an index save keeps the entry: another tracked file is renamed
    worktree.git(&["mv", "README.md", "GUIDE.md"]);

    // Then real git — the reader that trusts stat — still reports the change, though the
    // entry's stat matches the file to the byte
    let _host_git = real_git_interop(
        "real_git_still_sees_a_file_whose_content_changed_after_an_index_save_kept_its_entry",
    );
    assert_eq!(
        real_git_status(&worktree.root),
        "R  README.md -> GUIDE.md\n M src/lib.rs\n"
    );
}

/// What real git — the host's, a reader that trusts stat — reports as the work tree's changes.
fn real_git_status(root: &Path) -> String {
    let program = std::env::var_os(GIT_BIN_ENV)
        .expect("the interop guard names the host git; without one the test cannot run");
    let no_config = std::ffi::OsStr::new("/dev/null");
    let outcome = Command::new(&program)
        .args(["status", "--porcelain"])
        .current_dir(root)
        // The host's git config must not decide what status compares.
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", no_config)
        .output()
        .expect("real git runs");
    assert!(
        outcome.status.success(),
        "git status failed: {}",
        String::from_utf8_lossy(&outcome.stderr)
    );
    String::from_utf8_lossy(&outcome.stdout).into_owned()
}
