//! Commit pretty-printing: the `%`-placeholders of `--format=…` / `--pretty=format:…`, the built-in
//! `oneline` and `medium` layouts, and the ref decorations behind `%d` / `%D`. A placeholder the
//! stub does not implement is refused, never expanded to something else.

use std::collections::HashMap;

use crate::commit::Commit;
use crate::date;
use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::refs::{self, RefValue};
use crate::repo::Repo;

/// The refs naming each commit, as `%d` prints them.
pub struct Decorations {
    by_commit: HashMap<Oid, Vec<String>>,
    head: Option<(Oid, Option<String>)>,
}

impl Decorations {
    pub fn load(repo: &Repo) -> R<Decorations> {
        let mut by_commit: HashMap<Oid, Vec<String>> = HashMap::new();
        let mut listed = refs::list(repo, "refs/")?;
        listed.reverse();
        for r in listed {
            let label = if let Some(tag) = r.name.strip_prefix("refs/tags/") {
                format!("tag: {tag}")
            } else if let Some(branch) = r.name.strip_prefix("refs/heads/") {
                branch.to_string()
            } else if let Some(remote) = r.name.strip_prefix("refs/remotes/") {
                remote.to_string()
            } else {
                r.name.clone()
            };
            by_commit.entry(r.oid).or_default().push(label);
        }
        let head = match refs::read_raw(repo, "HEAD")? {
            Some(RefValue::Symbolic(target)) => refs::resolve(repo, &target)?.map(|oid| {
                let branch = target.strip_prefix("refs/heads/").map(str::to_string);
                (oid, branch)
            }),
            Some(RefValue::Direct(oid)) => Some((oid, None)),
            None => None,
        };
        Ok(Decorations { by_commit, head })
    }

    /// `HEAD -> main, tag: v1, feature` for `oid`, or `""`.
    pub fn names(&self, oid: &Oid) -> String {
        let mut names: Vec<String> = self.by_commit.get(oid).cloned().unwrap_or_default();
        if let Some((head_oid, branch)) = &self.head {
            if head_oid == oid {
                match branch {
                    Some(branch) => {
                        names.retain(|n| n != branch);
                        names.insert(0, format!("HEAD -> {branch}"));
                    }
                    None => names.insert(0, "HEAD".to_string()),
                }
            }
        }
        names.join(", ")
    }
}

/// What a layout needs to expand a commit.
pub struct Layout<'a> {
    pub repo: &'a Repo,
    pub decorations: Option<&'a Decorations>,
    /// The `--date=` format `%ad` / `%cd` use.
    pub date_format: &'a str,
}

fn person(commit: &Commit, role: char, field: char, layout: &Layout) -> R<String> {
    let sig = if role == 'a' {
        &commit.author
    } else {
        &commit.committer
    };
    Ok(match field {
        'n' | 'N' => sig.name.clone(),
        'e' | 'E' | 'l' => match field {
            'l' => sig.email.split('@').next().unwrap_or("").to_string(),
            _ => sig.email.clone(),
        },
        'd' => date::format(&sig.when, layout.date_format)?,
        'D' => date::format(&sig.when, "rfc2822")?,
        'i' => date::format(&sig.when, "iso")?,
        'I' => date::format(&sig.when, "iso-strict")?,
        's' => date::format(&sig.when, "short")?,
        't' => sig.when.unix.to_string(),
        'r' | 'R' => {
            return Err(Fail::refuse(
                "relative dates (`%ar`) depend on the clock and are not in the contract",
            ))
        }
        other => {
            return Err(Fail::refuse(format!(
                "placeholder `%{role}{other}` is not in the contract"
            )))
        }
    })
}

/// Expand `format` for `commit`.
pub fn expand(format: &str, oid: &Oid, commit: &Commit, layout: &Layout) -> R<String> {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(code) = chars.next() else {
            out.push('%');
            break;
        };
        match code {
            '%' => out.push('%'),
            'n' => out.push('\n'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                let byte = u8::from_str_radix(&hex, 16)
                    .map_err(|_| Fail::refuse(format!("`%x{hex}` is not a hex escape")))?;
                out.push(byte as char);
            }
            'H' => out.push_str(&oid.hex()),
            'h' => out.push_str(&layout.repo.store.abbreviate(oid, 7)?),
            'T' => out.push_str(&commit.tree.hex()),
            't' => out.push_str(&layout.repo.store.abbreviate(&commit.tree, 7)?),
            'P' => out.push_str(&join_oids(&commit.parents, None)?),
            'p' => out.push_str(&join_oids(&commit.parents, Some(layout.repo))?),
            's' => out.push_str(&commit.subject()),
            'b' => out.push_str(&commit.body()),
            'B' => out.push_str(&commit.message),
            'd' | 'D' => out.push_str(&decoration(code, oid, layout)?),
            'a' | 'c' => {
                let field = chars
                    .next()
                    .ok_or_else(|| Fail::refuse(format!("incomplete placeholder `%{code}`")))?;
                out.push_str(&person(commit, code, field, layout)?);
            }
            other => {
                return Err(Fail::refuse(format!(
                    "placeholder `%{other}` is not in the contract"
                )))
            }
        }
    }
    Ok(out)
}

fn join_oids(oids: &[Oid], abbreviate_in: Option<&Repo>) -> R<String> {
    let mut words = Vec::new();
    for oid in oids {
        words.push(match abbreviate_in {
            Some(repo) => repo.store.abbreviate(oid, 7)?,
            None => oid.hex(),
        });
    }
    Ok(words.join(" "))
}

fn decoration(code: char, oid: &Oid, layout: &Layout) -> R<String> {
    let decorations = layout
        .decorations
        .ok_or_else(|| Fail::refuse("decorations were not loaded"))?;
    let names = decorations.names(oid);
    Ok(match (code, names.is_empty()) {
        (_, true) => String::new(),
        ('d', false) => format!(" ({names})"),
        _ => names,
    })
}

/// The `commit <id>` block `git log` prints by default.
pub fn medium(oid: &Oid, commit: &Commit, layout: &Layout) -> R<String> {
    let mut out = format!("commit {oid}\n");
    if commit.parents.len() > 1 {
        out.push_str(&format!(
            "Merge: {}\n",
            join_oids(&commit.parents, Some(layout.repo))?
        ));
    }
    out.push_str(&format!(
        "Author: {} <{}>\nDate:   {}\n\n",
        commit.author.name,
        commit.author.email,
        date::format(&commit.author.when, layout.date_format)?
    ));
    for line in commit.message.trim_end().lines() {
        out.push_str(&format!("    {line}\n"));
    }
    Ok(out)
}
