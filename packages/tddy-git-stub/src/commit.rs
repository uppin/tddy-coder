//! Commit objects, byte-identical to git's for the same tree, parents, identity, dates and message.

use crate::fail::{Fail, R};
use crate::ident::Signature;
use crate::oid::Oid;
use crate::store::{Kind, Store};

#[derive(Clone, Debug)]
pub struct Commit {
    pub tree: Oid,
    pub parents: Vec<Oid>,
    pub author: Signature,
    pub committer: Signature,
    /// The message exactly as stored, normally ending in a newline.
    pub message: String,
}

impl Commit {
    pub fn encode(&self) -> Vec<u8> {
        let mut text = format!("tree {}\n", self.tree);
        for parent in &self.parents {
            text.push_str(&format!("parent {parent}\n"));
        }
        text.push_str(&format!("author {}\n", self.author.render()));
        text.push_str(&format!("committer {}\n", self.committer.render()));
        text.push('\n');
        text.push_str(&self.message);
        text.into_bytes()
    }

    pub fn parse(body: &[u8]) -> R<Commit> {
        let corrupt = || Fail::fatal("corrupt commit object");
        let text = String::from_utf8_lossy(body);
        let (headers, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let mut tree = None;
        let mut parents = Vec::new();
        let (mut author, mut committer) = (None, None);
        for line in headers.lines() {
            match line.split_once(' ') {
                Some(("tree", v)) => tree = Oid::from_hex(v),
                Some(("parent", v)) => parents.push(Oid::from_hex(v).ok_or_else(corrupt)?),
                Some(("author", v)) => author = Signature::parse(v),
                Some(("committer", v)) => committer = Signature::parse(v),
                _ => {}
            }
        }
        Ok(Commit {
            tree: tree.ok_or_else(corrupt)?,
            parents,
            author: author.ok_or_else(corrupt)?,
            committer: committer.ok_or_else(corrupt)?,
            message: message.to_string(),
        })
    }

    /// The first paragraph, its lines joined by spaces (`%s`).
    pub fn subject(&self) -> String {
        let mut lines = Vec::new();
        for line in self.message.lines() {
            if line.trim().is_empty() {
                if lines.is_empty() {
                    continue;
                }
                break;
            }
            lines.push(line.trim());
        }
        lines.join(" ")
    }

    /// Everything after the subject paragraph (`%b`), ending in a newline when not empty.
    pub fn body(&self) -> String {
        let trimmed = self.message.trim_start_matches('\n');
        match trimmed.split_once("\n\n") {
            Some((_, rest)) => rest.trim_start_matches('\n').to_string(),
            None => String::new(),
        }
    }
}

pub fn read_commit(store: &Store, oid: &Oid) -> R<Commit> {
    let object = store.get(oid)?;
    if object.kind != Kind::Commit {
        return Err(Fail::fatal(format!("{oid} is not a commit")));
    }
    Commit::parse(&object.body)
}

pub fn write_commit(store: &Store, commit: &Commit) -> R<Oid> {
    store.write(Kind::Commit, &commit.encode())
}

/// git's default message clean-up when none is edited: strip trailing whitespace of each line,
/// collapse runs of blank lines, drop leading and trailing blank lines, end with one newline.
pub fn clean_message(raw: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end();
        if line.is_empty() && lines.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return String::new();
    }
    format!("{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::When;

    fn who() -> Signature {
        Signature {
            name: "tddy".into(),
            email: "tddy@example.com".into(),
            when: When {
                unix: 1_700_000_000,
                tz: "+0000".into(),
            },
        }
    }

    #[test]
    fn a_commit_survives_an_encode_and_parse_round_trip() {
        // Given
        let commit = Commit {
            tree: Oid::from_hex("3ce6cc4c2b2d6d1d2a1d0d6b6a5e2f2b3f3d0e11").unwrap(),
            parents: vec![],
            author: who(),
            committer: who(),
            message: "first\n".into(),
        };
        // When
        let parsed = Commit::parse(&commit.encode()).unwrap();
        // Then
        assert_eq!(parsed.subject(), "first");
        assert_eq!(parsed.encode(), commit.encode());
    }

    #[test]
    fn a_message_is_cleaned_like_git_cleans_a_dash_m() {
        // Given
        let raw = "\n\nsubject  \n\n\n\nbody line   \n\n";
        // When
        let cleaned = clean_message(raw);
        // Then
        assert_eq!(cleaned, "subject\n\nbody line\n");
    }

    #[test]
    fn subject_and_body_split_at_the_first_blank_line() {
        // Given
        let commit = Commit {
            tree: Oid::NULL,
            parents: vec![],
            author: who(),
            committer: who(),
            message: "one\ntwo\n\nbody\n".into(),
        };
        // When / Then
        assert_eq!(commit.subject(), "one two");
        assert_eq!(commit.body(), "body\n");
    }
}
