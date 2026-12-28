//! The stat an index entry carries: what a reader that trusts stat — real git, and libgit2
//! through cargo — sees when it reads a repository the stub wrote. An index never says a file
//! it does not hold still carries the stat of what is on disk in its place.

mod support;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use support::{stub_git, FIXED_IDENTITY};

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

/// The stat of the file on disk, as a fresh stat'ing would take it: the same 10 words an
/// index entry carries — ctime, ctime nanoseconds, mtime, mtime nanoseconds, dev, ino, mode,
/// uid, gid, size.
fn the_on_disk_stat(path: &Path) -> [u32; 10] {
    let meta = fs::metadata(path).expect("the file is on disk");
    [
        meta.ctime() as u32,
        meta.ctime_nsec() as u32,
        meta.mtime() as u32,
        meta.mtime_nsec() as u32,
        meta.dev() as u32,
        meta.ino() as u32,
        0o100644,
        meta.uid(),
        meta.gid(),
        meta.len() as u32,
    ]
}

/// An entry of the binary v2 index the stub writes: the stat block it carries (ctime and
/// ctime nanoseconds, mtime and mtime nanoseconds, dev, ino, mode, uid, gid, size) and the
/// object id it hashes.
struct TheEntry {
    stat: [u32; 10],
    oid: [u8; 20],
}

impl TheEntry {
    /// The stat a reader that trusts stat compares: mtime seconds, mtime nanoseconds, size,
    /// inode.
    fn the_mtime_size_and_inode(&self) -> (u32, u32, u32, u32) {
        (self.stat[2], self.stat[3], self.stat[9], self.stat[5])
    }
}

/// The entry of `path` in the binary v2 index the stub wrote.
fn the_entry(index: &[u8], path: &str) -> TheEntry {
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
            let mut stat = [0u32; 10];
            for (word, slot) in index[at..at + 40].chunks_exact(4).zip(stat.iter_mut()) {
                *slot = u32::from_be_bytes(word.try_into().expect("the stat is whole"));
            }
            let mut oid = [0u8; 20];
            oid.copy_from_slice(&index[at + 40..at + 60]);
            return TheEntry { stat, oid };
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
        the_entry(&worktree.index_bytes(), "src/lib.rs").the_mtime_size_and_inode(),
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
        the_entry(&worktree.index_bytes(), "src/lib.rs").the_mtime_size_and_inode(),
        on_disk
    );
}

#[test]
fn an_unchanged_entry_keeps_its_whole_recorded_stat_and_id_when_the_index_is_rewritten() {
    // Given a committed tracked file whose entry recorded its stat and id, and the file
    // changed on disk to the same size since, at a different pinned mtime
    let worktree = a_committed_worktree();
    let recorded = the_entry(&worktree.index_bytes(), "src/lib.rs");
    fs::write(
        worktree.root.join("src/lib.rs"),
        "pub fn answer() -> u8 { 00 }\n",
    )
    .unwrap();
    pin_mtime(&worktree.root.join("src/lib.rs"), pinned(CHANGED_AT));

    // When an index save keeps the entry: another tracked file is renamed
    worktree.git(&["mv", "README.md", "GUIDE.md"]);

    // Then the rewritten index still carries the entry's whole recorded stat — nothing of
    // what the changed file is now on disk — under the id it always hashed
    let kept = the_entry(&worktree.index_bytes(), "src/lib.rs");
    assert_eq!(kept.stat, recorded.stat);
    assert_eq!(kept.oid, recorded.oid);
    let on_disk = the_on_disk_stat(&worktree.root.join("src/lib.rs"));
    assert_ne!(
        kept.stat, on_disk,
        "the entry must not carry the changed file's stat"
    );
}
