//! The index: the staged `path -> (mode, id)` map. It is the stub's own text format — one
//! `<octal mode> <id> <path>` line per entry — because nothing but the stub ever reads it.

use std::fs;

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::write_atomically;
use crate::tree::{Entry, Flat};

const HEADER: &str = "tddy-git-stub index 1";

/// Load this worktree's index (empty when there is none yet).
pub fn load(repo: &Repo) -> R<Flat> {
    let text = match fs::read_to_string(repo.index_path()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Flat::new()),
        Err(e) => return Err(e.into()),
    };
    let corrupt = || Fail::fatal("index file corrupt");
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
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

pub fn save(repo: &Repo, index: &Flat) -> R<()> {
    let mut text = format!("{HEADER}\n");
    for (path, entry) in index {
        if path.contains('\n') {
            return Err(Fail::refuse(format!(
                "path {path:?} contains a newline, which the stub's index cannot hold"
            )));
        }
        text.push_str(&format!("{:o} {} {path}\n", entry.mode, entry.oid));
    }
    write_atomically(&repo.index_path(), text.as_bytes())?;
    Ok(())
}
