//! `git show-ref [--head] [--heads] [--tags] [--verify] [--exists] [-q] [--hash[=<n>]] [<pattern>…]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::refs::{self, RefInfo};
use crate::repo::Repo;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut head, mut heads, mut tags, mut verify, mut exists, mut quiet) =
        (false, false, false, false, false, false);
    let mut hash: Option<usize> = None;
    let mut patterns: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("head", None) => head = true,
            Tok::Long("heads", None) => heads = true,
            Tok::Long("tags", None) => tags = true,
            Tok::Long("verify", None) => verify = true,
            Tok::Long("exists", None) => exists = true,
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Short('s') | Tok::Long("hash", None) => hash = Some(40),
            Tok::Long("hash", Some(n)) => {
                hash = Some(
                    n.parse::<usize>()
                        .map_err(|_| Fail::fatal("option `hash' expects a numerical value"))?
                        .clamp(4, 40),
                )
            }
            Tok::Pos(p) => patterns.push(p),
            other => return Err(unsupported("show-ref", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    if exists {
        return check_exists(&repo, &patterns);
    }
    if verify {
        return verify_refs(cx, &repo, &patterns, quiet, hash);
    }
    let mut found: Vec<RefInfo> = Vec::new();
    if head {
        if let Some(oid) = refs::resolve(&repo, "HEAD")? {
            found.push(RefInfo {
                name: "HEAD".into(),
                oid,
                symref: None,
            });
        }
    }
    for r in refs::list(&repo, "refs/")? {
        let wanted = match (heads, tags) {
            (false, false) => true,
            _ => {
                (heads && r.name.starts_with("refs/heads/"))
                    || (tags && r.name.starts_with("refs/tags/"))
            }
        };
        if wanted && matches_tail(&r.name, &patterns) {
            found.push(r);
        }
    }
    if found.is_empty() {
        return Err(Fail::Silent(1));
    }
    if !quiet {
        for r in &found {
            print_ref(cx, &repo, r, hash)?;
        }
    }
    Ok(())
}

/// A pattern matches the trailing path components of a ref name.
fn matches_tail(name: &str, patterns: &[&str]) -> bool {
    patterns.is_empty()
        || patterns
            .iter()
            .any(|p| name == *p || name.ends_with(&format!("/{p}")))
}

fn print_ref(cx: &Cx, repo: &Repo, r: &RefInfo, hash: Option<usize>) -> R<()> {
    match hash {
        Some(n) => cx.out(&format!("{}\n", repo.store.abbreviate(&r.oid, n)?)),
        None => cx.out(&format!("{} {}\n", r.oid, r.name)),
    }
    Ok(())
}

fn verify_refs(cx: &Cx, repo: &Repo, patterns: &[&str], quiet: bool, hash: Option<usize>) -> R<()> {
    if patterns.is_empty() {
        return Err(Fail::fatal("--verify requires a reference"));
    }
    for name in patterns {
        let valid = name.starts_with("refs/") || *name == "HEAD";
        let oid = if valid {
            refs::resolve(repo, name)?
        } else {
            None
        };
        match oid {
            Some(oid) => {
                if !quiet {
                    print_ref(
                        cx,
                        repo,
                        &RefInfo {
                            name: name.to_string(),
                            oid,
                            symref: None,
                        },
                        hash,
                    )?;
                }
            }
            None if quiet => return Err(Fail::Silent(1)),
            None => return Err(Fail::fatal(format!("'{name}' - not a valid ref"))),
        }
    }
    Ok(())
}

fn check_exists(repo: &Repo, patterns: &[&str]) -> R<()> {
    let [name] = patterns else {
        return Err(Fail::fatal("--exists requires a reference"));
    };
    if refs::read_raw(repo, name)?.is_some() {
        Ok(())
    } else {
        Err(Fail::Error(2, "reference does not exist".into()))
    }
}
