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
        write_atomically(&path, &zlib_stored(&bytes))?;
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
        let bytes = zlib_unstored(&bytes).ok_or_else(corrupt)?;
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

/// Write `bytes` to `path` through a temporary sibling, creating directories. The sibling's name ends in
/// `.lock`, as git's own does, so another git listing `refs/` meanwhile does not take it for a ref.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp{}.lock", std::process::id()));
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

/// `data` as a zlib stream of *stored* (uncompressed) deflate blocks: valid for any reader of loose
/// objects (host git included) without a compression dependency.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut chunks = data.chunks(0xffff).peekable();
    if chunks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(chunk) = chunks.next() {
        out.push(u8::from(chunks.peek().is_none()));
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

/// The bytes of a zlib stream made only of stored blocks (what [`zlib_stored`] writes); `None` for
/// any other stream. A file that is not a zlib stream at all is returned as it is.
fn zlib_unstored(file: &[u8]) -> Option<Vec<u8>> {
    let is_zlib = file.len() >= 2
        && file[0] == 0x78
        && (u16::from(file[0]) << 8 | u16::from(file[1])) % 31 == 0;
    if !is_zlib {
        return Some(file.to_vec());
    }
    let (mut at, mut out) = (2usize, Vec::new());
    loop {
        let head = *file.get(at)?;
        if head & 0b110 != 0 {
            return None;
        }
        let len = u16::from_le_bytes([*file.get(at + 1)?, *file.get(at + 2)?]) as usize;
        let body = file.get(at + 5..at + 5 + len)?;
        out.extend_from_slice(body);
        at += 5 + len;
        if head & 1 == 1 {
            return Some(out);
        }
    }
}

#[cfg(test)]
mod zlib_tests {
    use super::{zlib_stored, zlib_unstored};

    #[test]
    fn a_stored_zlib_stream_round_trips_empty_small_and_multi_block_data() {
        for len in [0usize, 1, 100, 0xffff, 0xffff + 1, 200_000] {
            // Given
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            // When
            let back = zlib_unstored(&zlib_stored(&data));
            // Then
            assert_eq!(back.as_deref(), Some(data.as_slice()), "{len} bytes");
        }
    }

    #[test]
    fn a_stream_header_git_would_read_is_a_valid_zlib_header() {
        // Given / When
        let stream = zlib_stored(b"blob 0\0");
        // Then — CMF 0x78, and (CMF*256 + FLG) a multiple of 31, as zlib requires
        assert_eq!(stream[0], 0x78);
        assert_eq!((u16::from(stream[0]) << 8 | u16::from(stream[1])) % 31, 0);
    }
}
