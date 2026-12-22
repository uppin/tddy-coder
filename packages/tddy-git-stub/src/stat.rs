//! What a commit prints about itself: the one-line shortstat (` 1 file changed, 1 insertion(+)`)
//! and the ` create mode 100644 a.txt` summary lines, between two trees. Per-file stat rows and
//! patches are the diff capability and are not here.

use crate::fail::{Fail, R};
use crate::rename;
use crate::repo::Repo;
use crate::tree::{Entry, Flat};

#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    /// The old path when the change is a rename.
    pub from: Option<String>,
    pub percent: u64,
    pub old: Option<Entry>,
    pub new: Option<Entry>,
}

/// The changes from `old` to `new`, renames detected, in path order.
pub fn changes(repo: &Repo, old: &Flat, new: &Flat) -> R<Vec<FileChange>> {
    let mut rows = Vec::new();
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    for (path, entry) in new {
        match old.get(path) {
            None => added.push((path.clone(), *entry)),
            Some(before) if before != entry => rows.push(FileChange {
                path: path.clone(),
                from: None,
                percent: 0,
                old: Some(*before),
                new: Some(*entry),
            }),
            Some(_) => {}
        }
    }
    for (path, entry) in old {
        if !new.contains_key(path) {
            removed.push((path.clone(), *entry));
        }
    }
    let pairs = rename::detect(repo, &removed, &added)?;
    for pair in &pairs {
        rows.push(FileChange {
            path: pair.to.clone(),
            from: Some(pair.from.clone()),
            percent: pair.percent(),
            old: old.get(&pair.from).copied(),
            new: new.get(&pair.to).copied(),
        });
    }
    for (path, entry) in added
        .iter()
        .filter(|(p, _)| !pairs.iter().any(|x| &x.to == p))
    {
        rows.push(FileChange {
            path: path.clone(),
            from: None,
            percent: 0,
            old: None,
            new: Some(*entry),
        });
    }
    for (path, entry) in removed
        .iter()
        .filter(|(p, _)| !pairs.iter().any(|x| &x.from == p))
    {
        rows.push(FileChange {
            path: path.clone(),
            from: None,
            percent: 0,
            old: Some(*entry),
            new: None,
        });
    }
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(rows)
}

/// Lines added and removed between two contents: the size of a minimal line edit script.
pub fn count_lines(old: &[u8], new: &[u8]) -> (usize, usize) {
    let split = |bytes: &'_ [u8]| -> Vec<Vec<u8>> {
        bytes
            .split_inclusive(|b| *b == b'\n')
            .map(<[u8]>::to_vec)
            .collect()
    };
    let (a, b) = (split(old), split(new));
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    let common = (a.len() + b.len() - edit_distance(a, b)) / 2;
    (b.len() - common, a.len() - common)
}

/// Myers' O(ND) shortest edit script length (insertions plus deletions).
fn edit_distance(a: &[Vec<u8>], b: &[Vec<u8>]) -> usize {
    let (n, m) = (a.len() as isize, b.len() as isize);
    if n == 0 || m == 0 {
        return (n + m) as usize;
    }
    let max = (n + m) as usize;
    let offset = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    for d in 0..=max as isize {
        for k in (-d..=d).step_by(2) {
            let idx = |k: isize| (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[idx(k - 1)] < v[idx(k + 1)]) {
                v[idx(k + 1)]
            } else {
                v[idx(k - 1)] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx(k)] = x;
            if x >= n && y >= m {
                return d as usize;
            }
        }
    }
    max
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|b| *b == 0)
}

/// `pprint_rename`: `dir/{old => new}/file`, or `old => new`.
fn rename_name(from: &str, to: &str) -> String {
    let prefix_len = from
        .bytes()
        .zip(to.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let prefix_len = from[..prefix_len].rfind('/').map_or(0, |i| i + 1);
    let (a, b) = (&from[prefix_len..], &to[prefix_len..]);
    let suffix_len = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let suffix_len = a.len().min(b.len()).min(suffix_len);
    let suffix_start = a.len() - suffix_len;
    let suffix_start = a[suffix_start..]
        .find('/')
        .map_or(a.len(), |i| suffix_start + i);
    let suffix_len = a.len() - suffix_start;
    let (mid_a, mid_b) = (&a[..a.len() - suffix_len], &b[..b.len() - suffix_len]);
    if prefix_len == 0 && suffix_len == 0 {
        return format!("{from} => {to}");
    }
    format!(
        "{}{{{mid_a} => {mid_b}}}{}",
        &from[..prefix_len],
        &a[a.len() - suffix_len..]
    )
}

/// Insertions and deletions over all of `changes`.
fn line_totals(repo: &Repo, changes: &[FileChange]) -> R<(usize, usize)> {
    let content = |entry: &Option<Entry>| -> R<Vec<u8>> {
        Ok(match entry {
            Some(e) => repo.store.get(&e.oid)?.body,
            None => Vec::new(),
        })
    };
    let (mut insertions, mut deletions) = (0, 0);
    for change in changes {
        let (old, new) = (content(&change.old)?, content(&change.new)?);
        if is_binary(&old) || is_binary(&new) {
            return Err(Fail::refuse(format!(
                "`{}` is binary: its shortstat is not in the contract (TODO(git-stub-diff))",
                change.path
            )));
        }
        let (added, deleted) = count_lines(&old, &new);
        insertions += added;
        deletions += deleted;
    }
    Ok((insertions, deletions))
}

/// The ` N files changed, X insertions(+), Y deletions(-)` line; empty when nothing changed.
pub fn render_shortstat(repo: &Repo, changes: &[FileChange]) -> R<String> {
    if changes.is_empty() {
        return Ok(String::new());
    }
    let (insertions, deletions) = line_totals(repo, changes)?;
    Ok(totals(changes.len(), insertions, deletions))
}

fn totals(files: usize, insertions: usize, deletions: usize) -> String {
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let mut line = format!(" {files} file{} changed", plural(files));
    if insertions > 0 || deletions == 0 {
        line.push_str(&format!(
            ", {insertions} insertion{}(+)",
            plural(insertions)
        ));
    }
    if deletions > 0 || insertions == 0 {
        line.push_str(&format!(", {deletions} deletion{}(-)", plural(deletions)));
    }
    line.push('\n');
    line
}

/// ` create mode …`, ` delete mode …`, ` rename … (NN%)` and ` mode change …` lines.
pub fn render_summary(changes: &[FileChange]) -> String {
    let mut out = String::new();
    for c in changes {
        match (&c.old, &c.new, &c.from) {
            (None, Some(new), _) => {
                out.push_str(&format!(" create mode {:06o} {}\n", new.mode, c.path))
            }
            (Some(old), None, _) => {
                out.push_str(&format!(" delete mode {:06o} {}\n", old.mode, c.path))
            }
            (Some(_), Some(_), Some(from)) => out.push_str(&format!(
                " rename {} ({}%)\n",
                rename_name(from, &c.path),
                c.percent
            )),
            (Some(old), Some(new), None) if old.mode != new.mode => out.push_str(&format!(
                " mode change {:06o} => {:06o} {}\n",
                old.mode, new.mode, c.path
            )),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_lines_gives_the_size_of_a_minimal_edit() {
        // Given
        let old = b"a\nb\nc\n";
        let new = b"a\nB\nc\nd\n";
        // When
        let counted = count_lines(old, new);
        // Then
        assert_eq!(counted, (2, 1));
    }

    #[test]
    fn a_new_file_counts_all_its_lines() {
        // Given / When / Then
        assert_eq!(count_lines(b"", b"x\ny\n"), (2, 0));
        assert_eq!(count_lines(b"x\n", b""), (0, 1));
    }

    #[test]
    fn a_rename_keeps_the_shared_directories_outside_the_braces() {
        // Given / When / Then
        assert_eq!(
            rename_name("a/b/old.rs", "a/b/new.rs"),
            "a/b/{old.rs => new.rs}"
        );
        assert_eq!(rename_name("old", "new"), "old => new");
        assert_eq!(rename_name("d/x/f", "e/x/f"), "{d => e}/x/f");
    }

    #[test]
    fn the_totals_line_pluralises_like_git() {
        // Given / When / Then
        assert_eq!(totals(1, 1, 0), " 1 file changed, 1 insertion(+)\n");
        assert_eq!(
            totals(2, 3, 1),
            " 2 files changed, 3 insertions(+), 1 deletion(-)\n"
        );
        assert_eq!(
            totals(1, 0, 0),
            " 1 file changed, 0 insertions(+), 0 deletions(-)\n"
        );
    }
}
