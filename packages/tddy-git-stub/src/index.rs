//! The index: the staged `path -> (mode, id)` map, in git's own index format version 2,
//! so the tools that read a repository the stub made (cargo, through libgit2) can list its
//! files. The stub's earlier text format is still read, so a repository an older stub made
//! keeps working; every write is v2.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use sha1::{Digest, Sha1};

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::write_atomically;
use crate::tree::{Entry, Flat};

const TEXT_HEADER: &str = "tddy-git-stub index 1";

/// Load this worktree's index (empty when there is none yet).
pub fn load(repo: &Repo) -> R<Flat> {
    let bytes = match fs::read(repo.index_path()) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Flat::new()),
        Err(e) => return Err(e.into()),
    };
    if bytes.starts_with(TEXT_HEADER.as_bytes()) {
        return load_text(&String::from_utf8_lossy(&bytes));
    }
    if bytes.starts_with(b"DIRC") {
        return load_binary(&bytes);
    }
    Err(Fail::fatal("index file corrupt"))
}

fn corrupt() -> Fail {
    Fail::fatal("index file corrupt")
}

fn load_text(text: &str) -> R<Flat> {
    let mut lines = text.lines();
    if lines.next() != Some(TEXT_HEADER) {
        return Err(corrupt());
    }
    let mut flat = Flat::new();
    for line in lines {
        let mut parts = line.splitn(3, ' ');
        let mode = parts
            .next()
            .and_then(|m| u32::from_str_radix(m, 8).ok())
            .ok_or_else(corrupt)?;
        let oid = parts.next().and_then(Oid::from_hex).ok_or_else(corrupt)?;
        let path = parts.next().ok_or_else(corrupt)?;
        flat.insert(path.to_string(), Entry { mode, oid });
    }
    Ok(flat)
}

/// Parse a v2/v3 index: fixed 62-byte entries (64 with v3's extended flags), extensions
/// skipped, the trailing SHA-1 over everything before it not checked (the stub trusts its
/// own file; git checks on its side). Unmerged (stage > 0) entries collapse to their first
/// stage — the stub keeps no stages of its own.
fn load_binary(bytes: &[u8]) -> R<Flat> {
    let u32_at = |at: usize| -> R<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
            .ok_or_else(corrupt)
    };
    let version = u32_at(4)?;
    if version != 2 && version != 3 {
        return Err(Fail::refuse(format!(
            "index format version {version} is not in the contract"
        )));
    }
    let count = u32_at(8)? as usize;
    let fixed = if version == 3 { 64 } else { 62 };
    let mut at = 12;
    let mut flat = Flat::new();
    for _ in 0..count {
        let entry = bytes.get(at..at + fixed).ok_or_else(corrupt)?;
        let mode = u32::from_be_bytes(entry[24..28].try_into().unwrap());
        let oid = Oid::from_bytes(&entry[40..60])?;
        let flags = u16::from_be_bytes(entry[60..62].try_into().unwrap());
        let name_len = (flags & 0x0FFF) as usize;
        let name_start = at + fixed;
        let name = if name_len < 0x0FFF {
            bytes
                .get(name_start..name_start + name_len)
                .ok_or_else(corrupt)?
        } else {
            let end = bytes[name_start..]
                .iter()
                .position(|b| *b == 0)
                .ok_or_else(corrupt)?
                + name_start;
            &bytes[name_start..end]
        };
        let path = String::from_utf8_lossy(name).into_owned();
        flat.entry(path).or_insert(Entry { mode, oid });
        let total = (fixed + name.len() + 8) / 8 * 8;
        at += total;
    }
    Ok(flat)
}

pub fn save(repo: &Repo, index: &Flat) -> R<()> {
    // The index lock is the one piece of git's locking the stub honours: a held
    // `index.lock` (another process mid-write) refuses every index write, as git's
    // does, and the write below takes the lock for its own duration.
    let mut lock_os = repo.index_path().into_os_string();
    lock_os.push(".lock");
    let lock = std::path::PathBuf::from(lock_os);
    if lock.exists() {
        return Err(Fail::Raw(
            128,
            format!(
                "fatal: Unable to create '{}': File exists.\n\nAnother git process seems to be running in this repository, e.g.\nan editor opened by 'git commit'. Please make sure all processes\nare terminated then try again. If it still fails, a git process\nmay have crashed in this repository earlier:\nremove the file manually to continue.\n",
                lock.display()
            ),
        ));
    }
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&lock, b"")?;
    struct LockGuard(std::path::PathBuf);
    impl Drop for LockGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = LockGuard(lock);
    let mut out = Vec::new();
    out.extend_from_slice(b"DIRC");
    out.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&(index.len() as u32).to_be_bytes());
    for (path, entry) in index {
        if path.contains('\n') {
            return Err(Fail::refuse(format!(
                "path {path:?} contains a newline, which the index cannot hold"
            )));
        }
        let stat = stat_for(repo, path, entry);
        out.extend_from_slice(&stat);
        out.extend_from_slice(&entry.oid.0);
        let flags: u16 = (path.len().min(0x0FFF)) as u16;
        out.extend_from_slice(&flags.to_be_bytes());
        out.extend_from_slice(path.as_bytes());
        let total = (62 + path.len() + 8) / 8 * 8;
        out.resize(out.len() + (total - (62 + path.len())), 0);
    }
    let digest: [u8; 20] = Sha1::digest(&out).into();
    out.extend_from_slice(&digest);
    write_atomically(&repo.index_path(), &out)?;
    Ok(())
}

/// The 40 bytes of stat an entry carries before its id: the work file's own stat when it
/// is there (so a reader that trusts stat sees what the stub hashed), zeroed otherwise,
/// with the blob's length as the size either way a file is missing.
fn stat_for(repo: &Repo, path: &str, entry: &Entry) -> Vec<u8> {
    use std::os::unix::fs::MetadataExt;
    let mut fields = [0u32; 10];
    let meta = repo
        .work_tree()
        .ok()
        .and_then(|root| fs::metadata(root.join(path)).ok());
    match &meta {
        Some(m) => {
            fields = [
                m.ctime() as u32,
                m.ctime_nsec() as u32,
                m.mtime() as u32,
                m.mtime_nsec() as u32,
                m.dev() as u32,
                m.ino() as u32,
                entry.mode,
                m.uid(),
                m.gid(),
                m.len() as u32,
            ];
        }
        None => {
            fields[6] = entry.mode;
            if let Ok(object) = repo.store.get(&entry.oid) {
                fields[9] = object.body.len() as u32;
            }
        }
    }
    // Mode sits at offset 24 in the entry; the stat block is everything before the id:
    // ctime, mtime (8), dev, ino, mode, uid, gid, size — 10 words, mode already placed.
    let mut bytes = Vec::with_capacity(40);
    for field in fields {
        bytes.extend_from_slice(&field.to_be_bytes());
    }
    bytes
}

/// Where this index records its intent-to-add paths (`git add -N`): a sidecar of one path per line,
/// next to whichever index file is in use. They are not staged — `commit` and `write-tree` never see
/// them — so they stay out of the staged map and `Flat` keeps meaning "what a commit would hold".
fn intent_path(repo: &Repo) -> PathBuf {
    let mut path = repo.index_path().into_os_string();
    path.push(".ita");
    path.into()
}

/// The paths added with `-N` that are still waiting: not staged since, and still on disk.
pub fn load_intent(repo: &Repo, staged: &Flat) -> R<BTreeSet<String>> {
    let text = match fs::read_to_string(intent_path(repo)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e.into()),
    };
    let work_tree = repo.work_tree()?;
    Ok(text
        .lines()
        .filter(|path| !staged.contains_key(*path) && work_tree.join(path).is_file())
        .map(str::to_string)
        .collect())
}

pub fn save_intent(repo: &Repo, paths: &BTreeSet<String>) -> R<()> {
    let text: String = paths.iter().map(|p| format!("{p}\n")).collect();
    write_atomically(&intent_path(repo), text.as_bytes())?;
    Ok(())
}

/// The staged entries plus the intent-to-add paths as empty blobs, which is how git lists them.
pub fn with_intent(repo: &Repo, staged: &Flat) -> R<Flat> {
    let mut all = staged.clone();
    let empty = Oid::of_object("blob", b"");
    for path in load_intent(repo, staged)? {
        all.insert(
            path,
            Entry {
                mode: 0o100644,
                oid: empty,
            },
        );
    }
    Ok(all)
}
