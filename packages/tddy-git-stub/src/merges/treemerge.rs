//! A three-way merge of two flat trees against their common ancestor's, path by path:
//! the content engine shared by `merge`, `merge-tree`, `rebase` and `stash apply`.

use std::collections::BTreeSet;

use crate::diffs::{is_binary, merge3_labeled};
use crate::fail::R;
use crate::repo::Repo;
use crate::store::Kind;
use crate::tree::{Entry, Flat, MODE_GITLINK, MODE_LINK};
use crate::unmerged::Stages;

/// One path the merge could not settle.
#[derive(Clone, Debug)]
pub struct Conflict {
    pub path: String,
    pub stages: Stages,
    /// The bytes the work tree (or a merged tree) holds for this path: conflict markers for
    /// a content conflict, the surviving side's bytes for modify/delete.
    pub bytes: Vec<u8>,
    pub mode: u32,
}

/// The outcome over every path: the settled entries and the conflicts.
pub struct Merged {
    /// Settled paths. A conflicted path appears here only for a caller building a tree
    /// (`merge-tree`): its entry holds [`Conflict::bytes`]. Callers staging a work tree
    /// must take conflicted paths out again and record their stages instead.
    pub flat: Flat,
    pub conflicts: Vec<Conflict>,
    /// `Auto-merging …` / `CONFLICT …` lines in path order, as git prints them: each as the
    /// group `merge-tree -z` names it, and the line itself.
    pub messages: Vec<(String, String)>,
}

fn bytes(repo: &Repo, entry: Option<&Entry>) -> R<Vec<u8>> {
    match entry {
        None => Ok(Vec::new()),
        Some(entry) => Ok(repo.store.get(&entry.oid)?.body),
    }
}

/// Merge `ours` and `theirs` against `base`. Marker labels are `our_label`/`their_label`.
pub fn merge_flats(
    repo: &Repo,
    base: &Flat,
    ours: &Flat,
    theirs: &Flat,
    our_label: &str,
    their_label: &str,
) -> R<Merged> {
    let paths: BTreeSet<&String> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    let mut out = Merged {
        flat: Flat::new(),
        conflicts: Vec::new(),
        messages: Vec::new(),
    };
    for path in paths {
        let (b, o, t) = (base.get(path), ours.get(path), theirs.get(path));
        if o == t {
            if let Some(entry) = o {
                out.flat.insert(path.clone(), *entry);
            }
            continue;
        }
        if b == o {
            if let Some(entry) = t {
                out.flat.insert(path.clone(), *entry);
            }
            continue;
        }
        if b == t {
            if let Some(entry) = o {
                out.flat.insert(path.clone(), *entry);
            }
            continue;
        }
        // Both sides changed the path in different ways: a merge is attempted.
        let stages = Stages {
            base: b.copied(),
            ours: o.copied(),
            theirs: t.copied(),
        };
        let (Some(oe), Some(te)) = (o, t) else {
            // One side deleted it, the other changed it: the changed side survives.
            let survivor = o.or(t).expect("a delete/change pair has a survivor");
            let content = bytes(repo, Some(survivor))?;
            out.messages.push((
                "CONFLICT (modify/delete)".to_string(),
                match o {
                    Some(_) => format!(
                        "CONFLICT (modify/delete): {path} deleted in {their_label} and modified in {our_label}.  Version {our_label} of {path} left in tree."
                    ),
                    None => format!(
                        "CONFLICT (modify/delete): {path} deleted in {our_label} and modified in {their_label}.  Version {their_label} of {path} left in tree."
                    ),
                },
            ));
            out.conflicts.push(Conflict {
                path: path.clone(),
                stages,
                bytes: content,
                mode: survivor.mode,
            });
            out.flat.insert(path.clone(), *survivor);
            continue;
        };
        // Both sides still hold the path. Links and gitlinks never content-merge.
        let base_bytes = bytes(repo, b)?;
        let our_bytes = bytes(repo, Some(oe))?;
        let their_bytes = bytes(repo, Some(te))?;
        let special = [b, o, t]
            .iter()
            .any(|e| e.is_some_and(|e| e.mode == MODE_LINK || e.mode == MODE_GITLINK));
        if special || is_binary(&base_bytes, &our_bytes) || is_binary(&base_bytes, &their_bytes) {
            if !special {
                out.messages
                    .push(("Auto-merging".to_string(), format!("Auto-merging {path}")));
            }
            out.messages.push((
                "CONFLICT (contents)".to_string(),
                format!("CONFLICT (content): Merge conflict in {path}"),
            ));
            out.conflicts.push(Conflict {
                path: path.clone(),
                stages,
                bytes: our_bytes,
                mode: oe.mode,
            });
            out.flat.insert(path.clone(), *oe);
            continue;
        }
        out.messages
            .push(("Auto-merging".to_string(), format!("Auto-merging {path}")));
        let (merged_bytes, conflicted) = merge3_labeled(
            &base_bytes,
            &our_bytes,
            &their_bytes,
            our_label,
            their_label,
        );
        // A mode change on one side and a content change on the other settle together;
        // the mode both sides agree on (or the only one changed) wins.
        let mode = if oe.mode == te.mode {
            oe.mode
        } else if b.is_some_and(|be| oe.mode == be.mode) {
            te.mode
        } else {
            oe.mode
        };
        if conflicted {
            let add_add = b.is_none();
            out.messages.push((
                if add_add {
                    "CONFLICT (add/add)"
                } else {
                    "CONFLICT (contents)"
                }
                .to_string(),
                if add_add {
                    format!("CONFLICT (add/add): Merge conflict in {path}")
                } else {
                    format!("CONFLICT (content): Merge conflict in {path}")
                },
            ));
            let oid = repo.store.write(Kind::Blob, &merged_bytes)?;
            out.conflicts.push(Conflict {
                path: path.clone(),
                stages,
                bytes: merged_bytes,
                mode,
            });
            out.flat.insert(path.clone(), Entry { mode, oid });
        } else {
            let oid = repo.store.write(Kind::Blob, &merged_bytes)?;
            out.flat.insert(path.clone(), Entry { mode, oid });
        }
    }
    Ok(out)
}
