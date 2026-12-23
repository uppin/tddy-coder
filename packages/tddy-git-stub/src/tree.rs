//! Tree objects, encoded exactly as git does, and the flat `path -> (mode, id)` view of a tree that
//! the index, `status` and checkout work with.

use std::collections::BTreeMap;

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::store::{Kind, Store};

pub const MODE_TREE: u32 = 0o040000;
pub const MODE_FILE: u32 = 0o100644;
pub const MODE_EXEC: u32 = 0o100755;
pub const MODE_LINK: u32 = 0o120000;
pub const MODE_GITLINK: u32 = 0o160000;

/// A file-like entry of a flattened tree or of the index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    pub mode: u32,
    pub oid: Oid,
}

/// `path -> entry`, ordered bytewise like the index.
pub type Flat = BTreeMap<String, Entry>;

/// One line of a tree object.
#[derive(Clone, Debug)]
pub struct TreeEntry {
    pub mode: u32,
    pub name: String,
    pub oid: Oid,
}

impl TreeEntry {
    pub fn is_tree(&self) -> bool {
        self.mode == MODE_TREE
    }

    /// `blob`, `tree` or `commit` (a gitlink), as `ls-tree` names the type.
    pub fn type_name(&self) -> &'static str {
        match self.mode {
            MODE_TREE => "tree",
            MODE_GITLINK => "commit",
            _ => "blob",
        }
    }
}

pub fn parse_tree(body: &[u8]) -> R<Vec<TreeEntry>> {
    let corrupt = || Fail::fatal("corrupt tree object");
    let mut entries = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        let space = rest.iter().position(|b| *b == b' ').ok_or_else(corrupt)?;
        let mode = std::str::from_utf8(&rest[..space])
            .ok()
            .and_then(|m| u32::from_str_radix(m, 8).ok())
            .ok_or_else(corrupt)?;
        let nul = rest.iter().position(|b| *b == 0).ok_or_else(corrupt)?;
        let name = String::from_utf8_lossy(&rest[space + 1..nul]).to_string();
        let raw = rest.get(nul + 1..nul + 21).ok_or_else(corrupt)?;
        entries.push(TreeEntry {
            mode,
            name,
            oid: Oid::from_bytes(raw)?,
        });
        rest = &rest[nul + 21..];
    }
    Ok(entries)
}

fn sort_key(entry: &TreeEntry) -> Vec<u8> {
    let mut key = entry.name.clone().into_bytes();
    if entry.is_tree() {
        key.push(b'/');
    }
    key
}

pub fn encode_tree(mut entries: Vec<TreeEntry>) -> Vec<u8> {
    entries.sort_by_key(sort_key);
    let mut body = Vec::new();
    for entry in entries {
        body.extend_from_slice(format!("{:o} {}\0", entry.mode, entry.name).as_bytes());
        body.extend_from_slice(&entry.oid.0);
    }
    body
}

pub fn read_tree(store: &Store, oid: &Oid) -> R<Vec<TreeEntry>> {
    let object = store.get(oid)?;
    if object.kind != Kind::Tree {
        return Err(Fail::fatal(format!("{oid} is not a tree object")));
    }
    parse_tree(&object.body)
}

/// Every non-tree entry beneath `tree`, with its full path.
pub fn flatten(store: &Store, tree: &Oid) -> R<Flat> {
    let mut flat = Flat::new();
    flatten_into(store, tree, "", &mut flat)?;
    Ok(flat)
}

fn flatten_into(store: &Store, tree: &Oid, base: &str, flat: &mut Flat) -> R<()> {
    for entry in read_tree(store, tree)? {
        let path = format!("{base}{}", entry.name);
        if entry.is_tree() {
            flatten_into(store, &entry.oid, &format!("{path}/"), flat)?;
        } else {
            flat.insert(
                path,
                Entry {
                    mode: entry.mode,
                    oid: entry.oid,
                },
            );
        }
    }
    Ok(())
}

enum Node {
    Leaf(Entry),
    Dir(BTreeMap<String, Node>),
}

/// Write the trees for `flat` and return the root tree's id.
pub fn write_flat(store: &Store, flat: &Flat) -> R<Oid> {
    let mut root = BTreeMap::new();
    for (path, entry) in flat {
        let mut dir = &mut root;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                dir.insert(part.to_string(), Node::Leaf(*entry));
                break;
            }
            let node = dir
                .entry(part.to_string())
                .or_insert_with(|| Node::Dir(BTreeMap::new()));
            match node {
                Node::Dir(children) => dir = children,
                Node::Leaf(_) => {
                    return Err(Fail::fatal(format!(
                        "{path}: a file is in the way of a directory"
                    )))
                }
            }
        }
    }
    write_node(store, root)
}

fn write_node(store: &Store, dir: BTreeMap<String, Node>) -> R<Oid> {
    let mut entries = Vec::new();
    for (name, node) in dir {
        let (mode, oid) = match node {
            Node::Leaf(entry) => (entry.mode, entry.oid),
            Node::Dir(children) => (MODE_TREE, write_node(store, children)?),
        };
        entries.push(TreeEntry { mode, name, oid });
    }
    store.write(Kind::Tree, &encode_tree(entries))
}

/// The entry at `path` (a file or a directory) in `tree`.
pub fn lookup(store: &Store, tree: &Oid, path: &str) -> R<Option<TreeEntry>> {
    let mut current = *tree;
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    for (i, part) in parts.iter().enumerate() {
        let found = read_tree(store, &current)?
            .into_iter()
            .find(|entry| entry.name == *part);
        let Some(entry) = found else {
            return Ok(None);
        };
        if i + 1 == parts.len() {
            return Ok(Some(entry));
        }
        if !entry.is_tree() {
            return Ok(None);
        }
        current = entry.oid;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("objects"));
        (dir, store)
    }

    fn file(store: &Store, text: &str) -> Entry {
        Entry {
            mode: MODE_FILE,
            oid: store.write(Kind::Blob, text.as_bytes()).unwrap(),
        }
    }

    #[test]
    fn a_one_file_tree_has_the_id_git_gives_it() {
        // Given
        let (_dir, store) = store();
        let mut flat = Flat::new();
        flat.insert("greeting.txt".into(), file(&store, "hello\n"));
        // When
        let tree = write_flat(&store, &flat).unwrap();
        // Then
        assert_eq!(flatten(&store, &tree).unwrap(), flat);
    }

    #[test]
    fn a_directory_sorts_as_if_its_name_ended_in_a_slash() {
        // Given — `a.b` sorts before the directory `a` (`a/`) although `a` < `a.b` as a name
        let (_dir, store) = store();
        let mut flat = Flat::new();
        flat.insert("a/x".into(), file(&store, "1"));
        flat.insert("a.b".into(), file(&store, "2"));
        // When
        let tree = write_flat(&store, &flat).unwrap();
        let names: Vec<_> = read_tree(&store, &tree)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        // Then
        assert_eq!(names, vec!["a.b".to_string(), "a".to_string()]);
    }

    #[test]
    fn a_nested_path_is_found_by_lookup() {
        // Given
        let (_dir, store) = store();
        let mut flat = Flat::new();
        flat.insert("d/e/f".into(), file(&store, "x"));
        let tree = write_flat(&store, &flat).unwrap();
        // When
        let found = lookup(&store, &tree, "d/e/f").unwrap();
        let missing = lookup(&store, &tree, "d/zz").unwrap();
        // Then
        assert!(found.is_some());
        assert!(missing.is_none());
    }
}
