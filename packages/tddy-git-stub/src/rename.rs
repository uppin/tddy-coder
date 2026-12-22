//! Rename detection between a set of removed and a set of added files, by git's own rules: exact
//! content matches first, then pairs whose content is at least 50% alike (`diffcore-delta`'s
//! span-hash estimate). Used by `status` and by the summary a commit prints.

use std::collections::HashMap;

use crate::fail::R;
use crate::repo::Repo;
use crate::tree::{Entry, MODE_EXEC, MODE_FILE};

/// git's `MAX_SCORE`; a score is a fraction of it.
pub const MAX_SCORE: u64 = 60000;
const MINIMUM_SCORE: u64 = 30000;
const HASHBASE: u32 = 107927;

/// A detected rename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub from: String,
    pub to: String,
    /// Out of [`MAX_SCORE`].
    pub score: u64,
}

impl Pair {
    /// The percentage git prints (`similarity index 95%`).
    pub fn percent(&self) -> u64 {
        self.score * 100 / MAX_SCORE
    }
}

fn is_regular(entry: &Entry) -> bool {
    entry.mode == MODE_FILE || entry.mode == MODE_EXEC
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Pair removed files with added ones. Both lists are `(path, entry)` sorted by path.
pub fn detect(repo: &Repo, removed: &[(String, Entry)], added: &[(String, Entry)]) -> R<Vec<Pair>> {
    let mut pairs = Vec::new();
    let mut src_used = vec![false; removed.len()];
    let mut dst_used = vec![false; added.len()];
    exact(removed, added, &mut src_used, &mut dst_used, &mut pairs);
    inexact(
        repo,
        removed,
        added,
        &mut src_used,
        &mut dst_used,
        &mut pairs,
    )?;
    pairs.sort_by(|a, b| a.to.cmp(&b.to));
    Ok(pairs)
}

fn exact(
    removed: &[(String, Entry)],
    added: &[(String, Entry)],
    src_used: &mut [bool],
    dst_used: &mut [bool],
    pairs: &mut Vec<Pair>,
) {
    let mut by_oid: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, (_, e)) in removed.iter().enumerate() {
        by_oid.entry(e.oid).or_default().push(i);
    }
    for (d, (dst_path, dst)) in added.iter().enumerate() {
        let candidates = by_oid.get(&dst.oid).map(Vec::as_slice).unwrap_or(&[]);
        let free = |i: &&usize| !src_used[**i] && is_same_kind(&removed[**i].1, dst);
        let best = candidates
            .iter()
            .filter(free)
            .find(|i| base_name(&removed[**i].0) == base_name(dst_path))
            .or_else(|| candidates.iter().find(free));
        if let Some(&s) = best {
            src_used[s] = true;
            dst_used[d] = true;
            pairs.push(Pair {
                from: removed[s].0.clone(),
                to: dst_path.clone(),
                score: MAX_SCORE,
            });
        }
    }
}

fn is_same_kind(a: &Entry, b: &Entry) -> bool {
    (is_regular(a) && is_regular(b)) || a.mode == b.mode
}

fn inexact(
    repo: &Repo,
    removed: &[(String, Entry)],
    added: &[(String, Entry)],
    src_used: &mut [bool],
    dst_used: &mut [bool],
    pairs: &mut Vec<Pair>,
) -> R<()> {
    let mut scored = Vec::new();
    for (d, (_, dst)) in added.iter().enumerate().filter(|(d, _)| !dst_used[*d]) {
        if !is_regular(dst) {
            continue;
        }
        let dst_body = repo.store.get(&dst.oid)?.body;
        for (s, (_, src)) in removed.iter().enumerate().filter(|(s, _)| !src_used[*s]) {
            if !is_regular(src) {
                continue;
            }
            let score = estimate(&repo.store.get(&src.oid)?.body, &dst_body);
            if score >= MINIMUM_SCORE {
                scored.push((score, d, s));
            }
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (score, d, s) in scored {
        if src_used[s] || dst_used[d] {
            continue;
        }
        src_used[s] = true;
        dst_used[d] = true;
        pairs.push(Pair {
            from: removed[s].0.clone(),
            to: added[d].0.clone(),
            score,
        });
    }
    Ok(())
}

/// git's `estimate_similarity` for two regular files' contents.
pub fn estimate(src: &[u8], dst: &[u8]) -> u64 {
    let max_size = src.len().max(dst.len()) as u64;
    let delta = src.len().abs_diff(dst.len()) as u64;
    if max_size == 0 || max_size * (MAX_SCORE - MINIMUM_SCORE) < delta * MAX_SCORE {
        return 0;
    }
    let (src_spans, dst_spans) = (span_hashes(src), span_hashes(dst));
    let (mut i, mut j, mut copied) = (0, 0, 0u64);
    while i < src_spans.len() && j < dst_spans.len() {
        match src_spans[i].0.cmp(&dst_spans[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                copied += src_spans[i].1.min(dst_spans[j].1);
                i += 1;
                j += 1;
            }
        }
    }
    copied * MAX_SCORE / max_size
}

/// `(hash, bytes)` of each line-or-64-byte chunk, merged by hash, sorted by hash.
fn span_hashes(buf: &[u8]) -> Vec<(u32, u64)> {
    let is_text = !buf.contains(&0);
    let mut spans: HashMap<u32, u64> = HashMap::new();
    let (mut n, mut accum1, mut accum2) = (0u64, 0u32, 0u32);
    for (i, &c) in buf.iter().enumerate() {
        let old = accum1;
        if is_text && c == b'\r' && buf.get(i + 1) == Some(&b'\n') {
            continue;
        }
        accum1 = (accum1 << 7) ^ (accum2 >> 25);
        accum2 = (accum2 << 7) ^ (old >> 25);
        accum1 = accum1.wrapping_add(c as u32);
        n += 1;
        if n < 64 && c != b'\n' {
            continue;
        }
        *spans.entry(chunk_hash(accum1, accum2)).or_default() += n;
        n = 0;
        accum1 = 0;
        accum2 = 0;
    }
    if n > 0 {
        *spans.entry(chunk_hash(accum1, accum2)).or_default() += n;
    }
    let mut sorted: Vec<_> = spans.into_iter().collect();
    sorted.sort();
    sorted
}

fn chunk_hash(accum1: u32, accum2: u32) -> u32 {
    accum1.wrapping_add(accum2.wrapping_mul(0x61)) % HASHBASE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_content_scores_the_maximum_and_unrelated_content_scores_low() {
        // Given
        let a = b"one\ntwo\nthree\nfour\n";
        let b = b"alpha\nbeta\ngamma\ndelta\n";
        // When / Then
        assert_eq!(estimate(a, a), MAX_SCORE);
        assert!(estimate(a, b) < 30000);
    }

    #[test]
    fn a_file_with_one_changed_line_out_of_four_is_a_rename_candidate() {
        // Given
        let a = b"one\ntwo\nthree\nfour\n";
        let b = b"one\ntwo\nthree\nFOUR!\n";
        // When
        let score = estimate(a, b);
        // Then
        assert!(score >= 30000, "{score}");
    }
}
