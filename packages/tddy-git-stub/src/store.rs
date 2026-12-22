//! The object store: content-addressed like git's, but each object is kept as the plain
//! `"<kind> <len>\0<body>"` bytes under `objects/xx/yyyy…` — nothing but this crate reads it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fail::{Fail, R};
use crate::oid::{Oid, HEX_LEN};

/// The four object kinds of git.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Blob,
    Tree,
    Commit,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Blob => "blob",
            Kind::Tree => "tree",
            Kind::Commit => "commit",
        }
    }

    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "blob" => Some(Kind::Blob),
            "tree" => Some(Kind::Tree),
            "commit" => Some(Kind::Commit),
            _ => None,
        }
    }
}

/// A stored object.
pub struct Object {
    pub kind: Kind,
    pub body: Vec<u8>,
}

/// A repository's object directory.
pub struct Store {
    dir: PathBuf,
}

/// What an abbreviated id resolved to.
pub enum Prefix {
    Unique(Oid),
    Ambiguous,
    Missing,
}

impl Store {
    pub fn new(objects_dir: PathBuf) -> Store {
        Store { dir: objects_dir }
    }

    fn path_of(&self, oid: &Oid) -> PathBuf {
        let hex = oid.hex();
        self.dir.join(&hex[..2]).join(&hex[2..])
    }

    pub fn exists(&self, oid: &Oid) -> bool {
        self.path_of(oid).is_file()
    }

    /// Store `body` as an object of `kind`; the id is git's for the same bytes.
    pub fn write(&self, kind: Kind, body: &[u8]) -> R<Oid> {
        let oid = Oid::of_object(kind.name(), body);
        let path = self.path_of(&oid);
        if path.is_file() {
            return Ok(oid);
        }
        let mut bytes = format!("{} {}\0", kind.name(), body.len()).into_bytes();
        bytes.extend_from_slice(body);
        write_atomically(&path, &bytes)?;
        Ok(oid)
    }

    /// The object `oid`, or `None` when it is not stored.
    pub fn read(&self, oid: &Oid) -> R<Option<Object>> {
        let bytes = match fs::read(self.path_of(oid)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let corrupt = || Fail::fatal(format!("object file for {oid} is corrupt"));
        let nul = bytes.iter().position(|b| *b == 0).ok_or_else(corrupt)?;
        let header = std::str::from_utf8(&bytes[..nul]).map_err(|_| corrupt())?;
        let (kind, _len) = header.split_once(' ').ok_or_else(corrupt)?;
        let kind = Kind::parse(kind).ok_or_else(corrupt)?;
        Ok(Some(Object {
            kind,
            body: bytes[nul + 1..].to_vec(),
        }))
    }

    /// The object `oid`; its absence is a fatal error naming it.
    pub fn get(&self, oid: &Oid) -> R<Object> {
        self.read(oid)?
            .ok_or_else(|| Fail::fatal(format!("bad object {oid}")))
    }

    /// Every stored id starting with the hex digits `prefix`.
    pub fn with_prefix(&self, prefix: &str) -> R<Vec<Oid>> {
        let mut found = Vec::new();
        if prefix.len() < 2 {
            return Ok(found);
        }
        let Ok(entries) = fs::read_dir(self.dir.join(&prefix[..2])) else {
            return Ok(found);
        };
        for entry in entries {
            let name = entry?.file_name().to_string_lossy().to_string();
            let hex = format!("{}{}", &prefix[..2], name);
            if hex.len() == HEX_LEN && hex.starts_with(prefix) {
                found.extend(Oid::from_hex(&hex));
            }
        }
        found.sort();
        Ok(found)
    }

    pub fn resolve_prefix(&self, prefix: &str) -> R<Prefix> {
        let mut found = self.with_prefix(prefix)?;
        Ok(match found.len() {
            0 => Prefix::Missing,
            1 => Prefix::Unique(found.remove(0)),
            _ => Prefix::Ambiguous,
        })
    }

    /// The shortest unambiguous abbreviation of `oid`, at least `min` digits.
    pub fn abbreviate(&self, oid: &Oid, min: usize) -> R<String> {
        let hex = oid.hex();
        let mut len = min.clamp(4, HEX_LEN);
        while len < HEX_LEN && self.with_prefix(&hex[..len])?.len() > 1 {
            len += 1;
        }
        Ok(hex[..len].to_string())
    }
}

/// Write `bytes` to `path` through a temporary sibling, creating directories.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("objects"));
        (dir, store)
    }

    #[test]
    fn a_written_blob_reads_back_and_has_gits_id() {
        // Given
        let (_dir, store) = store();
        // When
        let oid = store.write(Kind::Blob, b"hello\n").unwrap();
        let object = store.get(&oid).unwrap();
        // Then
        assert_eq!(oid.hex(), "ce013625030ba8dba906f756967f9e9ca394464a");
        assert_eq!(object.kind, Kind::Blob);
        assert_eq!(object.body, b"hello\n");
    }

    #[test]
    fn an_abbreviation_is_at_least_the_asked_length_and_resolves_back() {
        // Given
        let (_dir, store) = store();
        let oid = store.write(Kind::Blob, b"hello\n").unwrap();
        // When
        let short = store.abbreviate(&oid, 7).unwrap();
        // Then
        assert_eq!(short, "ce01362");
        assert!(matches!(
            store.resolve_prefix(&short).unwrap(),
            Prefix::Unique(found) if found == oid
        ));
    }

    #[test]
    fn a_missing_object_reads_as_none() {
        // Given
        let (_dir, store) = store();
        // When
        let found = store.read(&Oid::NULL).unwrap();
        // Then
        assert!(found.is_none());
    }
}
