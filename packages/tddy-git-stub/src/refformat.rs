//! `--format` atoms for refs (`%(refname:short)`, `%(objectname)`, `%(committerdate:iso)`, …) and
//! the `--sort` keys, shared by `for-each-ref` and `branch`.

use std::cmp::Ordering;

use crate::commit::Commit;
use crate::date;
use crate::fail::{Fail, R};
use crate::refs::{self, RefInfo};
use crate::repo::Repo;
use crate::revparse::shorten_ref;
use crate::store::Kind;

/// git atoms the stub does not implement; naming one is a refusal, not an unknown field.
const UNSUPPORTED: &[&str] = &[
    "align",
    "if",
    "then",
    "else",
    "end",
    "color",
    "worktreepath",
    "rest",
    "ahead-behind",
    "trailers",
    "describe",
    "signature",
    "raw",
    "push",
    "creator",
    "tag",
    "taggername",
    "taggeremail",
    "taggerdate",
    "deltabase",
    "contents:trailers",
    "contents:signature",
    "contents:lines",
];

/// A ref with what its atoms need.
pub struct Row {
    pub info: RefInfo,
    pub kind: Kind,
    pub size: usize,
    pub commit: Option<Commit>,
}

pub struct RefContext<'a> {
    pub repo: &'a Repo,
    /// The full name of the branch HEAD is on, if any.
    pub head_ref: Option<String>,
}

pub fn load_rows(repo: &Repo, listed: Vec<RefInfo>) -> R<Vec<Row>> {
    let mut rows = Vec::new();
    for info in listed {
        let object = repo.store.get(&info.oid)?;
        let commit = (object.kind == Kind::Commit)
            .then(|| Commit::parse(&object.body))
            .transpose()?;
        rows.push(Row {
            kind: object.kind,
            size: object.body.len(),
            commit,
            info,
        });
    }
    Ok(rows)
}

pub fn head_ref(repo: &Repo) -> R<Option<String>> {
    Ok(match refs::read_raw(repo, "HEAD")? {
        Some(refs::RefValue::Symbolic(target)) => Some(target),
        _ => None,
    })
}

/// Expand `format` for one ref. `%%` is a percent sign and `%xx` a hex byte.
pub fn expand(format: &str, row: &Row, cx: &RefContext) -> R<String> {
    let mut out = String::new();
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('%') {
            out.push('%');
            rest = after;
        } else if let Some(body) = rest.strip_prefix('(') {
            let close = body
                .find(')')
                .ok_or_else(|| Fail::fatal(format!("malformed format string %({body}")))?;
            out.push_str(&atom(&body[..close], row, cx)?);
            rest = &body[close + 1..];
        } else if rest.len() >= 2
            && rest.is_char_boundary(2)
            && u8::from_str_radix(&rest[..2], 16).is_ok()
        {
            out.push(u8::from_str_radix(&rest[..2], 16).unwrap_or(b'?') as char);
            rest = &rest[2..];
        } else {
            return Err(Fail::fatal(format!("bad format string at `%{rest}`")));
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn strip_components(name: &str, arg: &str, from_front: bool) -> R<String> {
    let n: i64 = arg
        .parse()
        .map_err(|_| Fail::fatal(format!("expected positive integer, got `{arg}`")))?;
    let parts: Vec<&str> = name.split('/').collect();
    let keep = |count: usize, front: bool| {
        if front {
            parts[parts.len().min(count)..].join("/")
        } else {
            parts[..parts.len().saturating_sub(count)].join("/")
        }
    };
    Ok(if n >= 0 {
        keep(n as usize, from_front)
    } else {
        let kept = (-n) as usize;
        if from_front {
            parts[parts.len().saturating_sub(kept)..].join("/")
        } else {
            parts[..parts.len().min(kept)].join("/")
        }
    })
}

fn refname_atom(arg: Option<&str>, row: &Row, cx: &RefContext) -> R<String> {
    let name = &row.info.name;
    match arg {
        None => Ok(name.clone()),
        Some("short") => shorten_ref(cx.repo, name),
        Some(a) => match a.split_once('=') {
            Some(("lstrip" | "strip", n)) => strip_components(name, n, true),
            Some(("rstrip", n)) => strip_components(name, n, false),
            _ => Err(Fail::fatal(format!(
                "unrecognized %(refname) argument: {a}"
            ))),
        },
    }
}

fn objectname_atom(arg: Option<&str>, row: &Row, cx: &RefContext) -> R<String> {
    let oid = &row.info.oid;
    match arg {
        None => Ok(oid.hex()),
        Some("short") => cx.repo.store.abbreviate(oid, 7),
        Some(a) => match a
            .strip_prefix("short=")
            .and_then(|n| n.parse::<usize>().ok())
        {
            Some(n) => cx.repo.store.abbreviate(oid, n),
            None => Err(Fail::refuse(format!(
                "`%(objectname:{a})` is not in the contract"
            ))),
        },
    }
}

fn upstream_atom(arg: Option<&str>, row: &Row, cx: &RefContext) -> R<String> {
    let Some(branch) = row.info.name.strip_prefix("refs/heads/") else {
        return Ok(String::new());
    };
    let (remote, merge) = (
        cx.repo.config.string(&format!("branch.{branch}.remote")),
        cx.repo.config.string(&format!("branch.{branch}.merge")),
    );
    let (Some(remote), Some(merge)) = (remote, merge) else {
        return Ok(String::new());
    };
    let Some(short) = merge.strip_prefix("refs/heads/") else {
        return Ok(String::new());
    };
    let full = if remote == "." {
        merge.clone()
    } else {
        format!("refs/remotes/{remote}/{short}")
    };
    match arg {
        None => Ok(full),
        Some("short") => shorten_ref(cx.repo, &full),
        Some(a) => Err(Fail::refuse(format!(
            "`%(upstream:{a})` is not in the contract"
        ))),
    }
}

fn person_atom(name: &str, arg: Option<&str>, row: &Row) -> R<String> {
    let Some(commit) = &row.commit else {
        return Ok(String::new());
    };
    let (sig, field) = if let Some(f) = name.strip_prefix("committer") {
        (&commit.committer, f)
    } else {
        (&commit.author, name.strip_prefix("author").unwrap_or(""))
    };
    Ok(match (field, arg) {
        ("name", None) => sig.name.clone(),
        ("email", None) => format!("<{}>", sig.email),
        ("", None) => sig.render(),
        ("date", fmt) => date::format(&sig.when, fmt.unwrap_or("default"))?,
        _ => {
            return Err(Fail::refuse(format!(
                "`%({name}{})` is not in the contract",
                arg.map(|a| format!(":{a}")).unwrap_or_default()
            )))
        }
    })
}

fn atom(spec: &str, row: &Row, cx: &RefContext) -> R<String> {
    let (name, arg) = match spec.split_once(':') {
        Some((n, a)) => (n, Some(a)),
        None => (spec, None),
    };
    if UNSUPPORTED.contains(&name) || UNSUPPORTED.contains(&spec) {
        return Err(Fail::refuse(format!("`%({spec})` is not in the contract")));
    }
    if let Some(base) = name.strip_prefix('*') {
        // Dereferenced atoms describe an annotated tag's target; the stub has no tag objects.
        atom(&spec[1..], row, cx)
            .map_err(|_| Fail::fatal(format!("unknown field name: {base}")))?;
        return Ok(String::new());
    }
    let commit = |f: &dyn Fn(&Commit) -> String| row.commit.as_ref().map(f).unwrap_or_default();
    Ok(match name {
        "refname" => refname_atom(arg, row, cx)?,
        "objectname" => objectname_atom(arg, row, cx)?,
        "objecttype" => row.kind.name().to_string(),
        "objectsize" => row.size.to_string(),
        "HEAD" => if cx.head_ref.as_deref() == Some(&row.info.name) {
            "*"
        } else {
            " "
        }
        .to_string(),
        "symref" => row.info.symref.clone().unwrap_or_default(),
        "upstream" => upstream_atom(arg, row, cx)?,
        "creatordate" => person_atom("committerdate", arg, row)?,
        "committerdate" | "committername" | "committeremail" | "committer" | "authordate"
        | "authorname" | "authoremail" | "author" => person_atom(name, arg, row)?,
        "subject" => commit(&|c| c.subject()),
        "body" => commit(&|c| c.body()),
        "contents" => match arg {
            None => commit(&|c| c.message.clone()),
            Some("subject") => commit(&|c| c.subject()),
            Some("body") => commit(&|c| c.body()),
            Some(a) => {
                return Err(Fail::refuse(format!(
                    "`%(contents:{a})` is not in the contract"
                )))
            }
        },
        "tree" => commit(&|c| c.tree.hex()),
        "parent" => commit(&|c| {
            c.parents
                .iter()
                .map(|p| p.hex())
                .collect::<Vec<_>>()
                .join(" ")
        }),
        "numparent" => commit(&|c| c.parents.len().to_string()),
        other => return Err(Fail::fatal(format!("unknown field name: {other}"))),
    })
}

/// One `--sort` key's value for a row.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    Number(i64),
    Text(String),
}

fn sort_value(key: &str, row: &Row, cx: &RefContext) -> R<Value> {
    let name = key.split(':').next().unwrap_or(key);
    Ok(match name {
        "committerdate" | "authordate" | "creatordate" => {
            let unix = row.commit.as_ref().map(|c| match name {
                "authordate" => c.author.when.unix,
                _ => c.committer.when.unix,
            });
            Value::Number(unix.unwrap_or(0))
        }
        "objectsize" => Value::Number(row.size as i64),
        "numparent" => Value::Number(row.commit.as_ref().map_or(0, |c| c.parents.len() as i64)),
        _ => Value::Text(atom(key, row, cx)?),
    })
}

/// Sort `rows` by `keys` (`-key` descending; the last key is the primary one), ties by ref name.
pub fn sort(rows: &mut Vec<Row>, keys: &[String], cx: &RefContext) -> R<()> {
    let mut keyed = Vec::new();
    for row in rows.drain(..) {
        let mut values = Vec::new();
        for key in keys {
            let (descending, key) = match key.strip_prefix('-') {
                Some(k) => (true, k),
                None => (false, key.as_str()),
            };
            values.push((descending, sort_value(key, &row, cx)?));
        }
        keyed.push((values, row));
    }
    keyed.sort_by(|(a, ra), (b, rb)| {
        for ((desc, x), (_, y)) in a.iter().zip(b).rev() {
            let ord = x.cmp(y);
            let ord = if *desc { ord.reverse() } else { ord };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        ra.info.name.cmp(&rb.info.name)
    });
    rows.extend(keyed.into_iter().map(|(_, row)| row));
    Ok(())
}
