//! The stat an index entry carries: what a reader that trusts stat — real git, and libgit2
//! through cargo — sees when it reads a repository the stub wrote. An index never says a file
//! it does not hold still carries the stat of what is on disk in its place.

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use support::{stub_git, FIXED_IDENTITY};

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
    git(&root, &env, &["add", "."]);
    git(&root, &env, &["commit", "-m", "start the work"]);
    ACommittedWorktree {
        _parent: parent,
        root,
        env,
    }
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
