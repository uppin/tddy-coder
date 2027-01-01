//! Copying objects between two local repositories.

use std::fs;

use crate::fail::R;
use crate::oid::HEX_LEN;
use crate::repo::Repo;
use crate::store::write_atomically;

/// Copy every loose object from `src` to `dst` that `dst` is missing, returning how
/// many objects the destination now holds (the figure `clone` reports as progress).
///
/// Somebody may be committing to `src` meanwhile. An object is stored before the ref that names it, so
/// a caller that reads the refs it will write **before** this call gets everything behind them; one
/// that reads them after it can write a ref whose commit was not there to copy yet.
pub(super) fn copy_objects(src: &Repo, dst: &Repo) -> R<usize> {
    let to = dst.common_dir.join("objects");
    for (dir, file) in object_names(src) {
        let dest = to.join(&dir).join(&file);
        if !dest.is_file() {
            let from = src.common_dir.join("objects").join(&dir).join(&file);
            write_atomically(&dest, &fs::read(from)?)?;
        }
    }
    Ok(object_names(dst).len())
}

/// The `xx`/`yyyy…` names of every loose object of `repo`. A file another git is still writing has a
/// temporary name, which is not an object's.
fn object_names(repo: &Repo) -> Vec<(String, String)> {
    let objects = repo.common_dir.join("objects");
    let names_in = |dir: &std::path::Path, len: usize| -> Vec<String> {
        let entries = fs::read_dir(dir).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.len() == len && name.chars().all(|c| c.is_ascii_hexdigit()))
            .collect()
    };
    let mut found = Vec::new();
    for dir in names_in(&objects, 2) {
        for file in names_in(&objects.join(&dir), HEX_LEN - 2) {
            found.push((dir.clone(), file));
        }
    }
    found
}
