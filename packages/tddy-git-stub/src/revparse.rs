//! Revision names: `HEAD`, branches, tags, abbreviated ids, `^`, `~`, `^{type}` and `<rev>:<path>`.
//! Upstream forms (`@{upstream}`, `@{u}`) resolve through `branch.<name>.remote|merge`;
//! other `@{…}` forms need the reflog (`:/regex` too) and are refused, never guessed.

use crate::commit::read_commit;
use crate::fail::{Fail, R};
use crate::head;
use crate::index;
use crate::oid::{Oid, HEX_LEN};
use crate::refs;
use crate::repo::Repo;
use crate::store::{Kind, Prefix};
use crate::tree;

/// git's `ref_rev_parse_rules`, in order.
const RULES: [&str; 6] = [
    "{}",
    "refs/{}",
    "refs/tags/{}",
    "refs/heads/{}",
    "refs/remotes/{}",
    "refs/remotes/{}/HEAD",
];

fn rule_name(rule: &str, name: &str) -> String {
    rule.replace("{}", name)
}

fn may_be_root_ref(name: &str) -> bool {
    name.starts_with("refs/") || name.chars().all(|c| c.is_ascii_uppercase() || c == '_')
}

/// The full name of the ref `name` abbreviates, by git's lookup order.
pub fn dwim_ref(repo: &Repo, name: &str) -> R<Option<(String, Oid)>> {
    for (i, rule) in RULES.iter().enumerate() {
        let candidate = rule_name(rule, name);
        if i == 0 && !may_be_root_ref(name) {
            continue;
        }
        if let Some((_, oid)) = refs::resolve_full(repo, &candidate)? {
            return Ok(Some((candidate, oid)));
        }
    }
    Ok(None)
}

/// The shortest unambiguous name of `full` (`refs/heads/main` → `main`).
pub fn shorten_ref(repo: &Repo, full: &str) -> R<String> {
    for i in (1..RULES.len()).rev() {
        let (prefix, suffix) = RULES[i].split_once("{}").unwrap_or((RULES[i], ""));
        let Some(rest) = full.strip_prefix(prefix) else {
            continue;
        };
        let Some(short) = rest.strip_suffix(suffix) else {
            continue;
        };
        let mut ambiguous = false;
        for rule in RULES.iter().take(i) {
            let other = rule_name(rule, short);
            if (rule != &RULES[0] || may_be_root_ref(short))
                && refs::read_raw(repo, &other)?.is_some()
            {
                ambiguous = true;
            }
        }
        if !ambiguous && !short.is_empty() {
            return Ok(short.to_string());
        }
    }
    Ok(full.to_string())
}

/// The branch `spec` asks the upstream of (`@{upstream}`/`@{u}`), or `None` when it is
/// not an upstream form. The empty branch means the current one.
pub fn split_upstream(spec: &str) -> Option<&str> {
    spec.strip_suffix("@{upstream}")
        .or_else(|| spec.strip_suffix("@{u}"))
}

/// The upstream's remote and merge ref (`branch.<name>.remote|merge`), when configured.
pub fn upstream_of(repo: &Repo, branch: Option<&str>) -> R<Option<(String, String)>> {
    let branch = match branch {
        Some(b) if !b.is_empty() => b.to_string(),
        _ => match head::read(repo)? {
            head::Head::Branch { name, .. } => name
                .strip_prefix("refs/heads/")
                .unwrap_or(&name)
                .to_string(),
            head::Head::Detached(_) => return Ok(None),
        },
    };
    match (
        repo.config.string(&format!("branch.{branch}.remote")),
        repo.config.string(&format!("branch.{branch}.merge")),
    ) {
        (Some(remote), Some(merge)) => Ok(Some((remote, merge))),
        _ => Ok(None),
    }
}

/// The upstream's remote-tracking ref and id, when the branch has an upstream that exists here.
pub fn upstream_tracking(repo: &Repo, branch: Option<&str>) -> R<Option<(String, Oid)>> {
    let Some((remote, merge)) = upstream_of(repo, branch)? else {
        return Ok(None);
    };
    let short = merge.strip_prefix("refs/heads/").unwrap_or(&merge);
    let full = format!("refs/remotes/{remote}/{short}");
    Ok(refs::resolve(repo, &full)?.map(|oid| (full, oid)))
}

/// What a revision expression named, when it named something.
pub fn resolve(repo: &Repo, spec: &str) -> R<Option<Oid>> {
    if spec.contains("@{")
        && split_upstream(spec.split_once(':').map(|(rev, _)| rev).unwrap_or(spec)).is_none()
    {
        return Err(Fail::refuse(format!(
            "revision `{spec}` needs the reflog, which the stub does not keep"
        )));
    }
    if spec.starts_with(":/") {
        return Err(Fail::refuse(
            "`:/<regex>` revisions are not in the contract",
        ));
    }
    if let Some(path) = spec.strip_prefix(':') {
        // `:<stage>:<path>` with a stage of 1..=3 names a conflict stage; stage 0 (or
        // no stage) is the index entry itself.
        let (stage, path) = match path.split_once(':') {
            Some((digit, rest)) if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                (digit.as_bytes()[0] - b'0', rest)
            }
            _ => (0, path),
        };
        if stage == 0 {
            return index_entry(repo, path);
        }
        let path = relative_to_root(repo, path)?;
        return Ok(crate::unmerged::load(repo)?
            .get(&path)
            .and_then(|stages| stages.stage(stage))
            .map(|entry| entry.oid));
    }
    let (rev, path) = match spec.split_once(':') {
        Some((rev, path)) => (rev, Some(path)),
        None => (spec, None),
    };
    let Some(oid) = resolve_upstream_or_rev(repo, rev)? else {
        return Ok(None);
    };
    match path {
        None => Ok(Some(oid)),
        Some(path) => path_in_tree(repo, &oid, path),
    }
}

/// `rev`, which may itself be an upstream form.
fn resolve_upstream_or_rev(repo: &Repo, rev: &str) -> R<Option<Oid>> {
    if let Some(branch) = split_upstream(rev) {
        let branch = if branch.is_empty() {
            None
        } else {
            Some(branch)
        };
        return Ok(upstream_tracking(repo, branch)?.map(|(_, oid)| oid));
    }
    resolve_rev(repo, rev)
}

/// [`resolve`], peeled to the commit it names (`<spec>^{commit}`).
pub fn resolve_commit(repo: &Repo, spec: &str) -> R<Option<Oid>> {
    let Some(oid) = resolve(repo, spec)? else {
        return Ok(None);
    };
    peel(repo, &oid, "commit")
}

fn index_entry(repo: &Repo, path: &str) -> R<Option<Oid>> {
    let path = relative_to_root(repo, path)?;
    Ok(index::load(repo)?.get(&path).map(|e| e.oid))
}

/// `./name` and `../name` after `<rev>:` or `:` are relative to the working directory, not the
/// repository root; anything else is already root-relative.
fn relative_to_root(repo: &Repo, path: &str) -> R<String> {
    if !(path.starts_with("./") || path.starts_with("../")) {
        return Ok(path.to_string());
    }
    let prefix = repo.prefix().unwrap_or_default();
    let mut parts: Vec<&str> = prefix.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(Fail::fatal(format!(
                        "'{path}' is outside repository at '{}'",
                        repo.work_tree()
                            .map(|w| w.display().to_string())
                            .unwrap_or_default()
                    )));
                }
            }
            name => parts.push(name),
        }
    }
    Ok(parts.join("/"))
}

fn path_in_tree(repo: &Repo, rev: &Oid, path: &str) -> R<Option<Oid>> {
    let Some(root) = peel(repo, rev, "tree")? else {
        return Ok(None);
    };
    let path = relative_to_root(repo, path)?;
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return Ok(Some(root));
    }
    Ok(tree::lookup(&repo.store, &root, path)?.map(|e| e.oid))
}

/// `<rev>` with its `^`, `~` and `^{type}` suffixes.
fn resolve_rev(repo: &Repo, rev: &str) -> R<Option<Oid>> {
    let split = rev.find(['^', '~']).unwrap_or(rev.len());
    let (base, mut suffix) = rev.split_at(split);
    let Some(mut current) = resolve_base(repo, base)? else {
        return Ok(None);
    };
    while !suffix.is_empty() {
        let (next, rest) = match apply_suffix(repo, &current, suffix)? {
            Some(pair) => pair,
            None => return Ok(None),
        };
        current = next;
        suffix = rest;
    }
    Ok(Some(current))
}

fn apply_suffix<'a>(repo: &Repo, from: &Oid, suffix: &'a str) -> R<Option<(Oid, &'a str)>> {
    let op = suffix.as_bytes()[0];
    let after = &suffix[1..];
    if op == b'^' && after.starts_with('{') {
        let Some(close) = after.find('}') else {
            return Ok(None);
        };
        let wanted = &after[1..close];
        let peeled = if wanted.is_empty() {
            Some(*from)
        } else {
            peel(repo, from, wanted)?
        };
        return Ok(peeled.map(|oid| (oid, &after[close + 1..])));
    }
    let digits_end = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    let (digits, rest) = after.split_at(digits_end);
    let n: usize = if digits.is_empty() {
        1
    } else {
        digits.parse().unwrap_or(usize::MAX)
    };
    let Some(commit) = peel(repo, from, "commit")? else {
        return Ok(None);
    };
    let found = if op == b'^' {
        parent_n(repo, &commit, n)?
    } else {
        first_parent_n(repo, &commit, n)?
    };
    Ok(found.map(|oid| (oid, rest)))
}

fn parent_n(repo: &Repo, commit: &Oid, n: usize) -> R<Option<Oid>> {
    if n == 0 {
        return Ok(Some(*commit));
    }
    Ok(read_commit(&repo.store, commit)?
        .parents
        .get(n - 1)
        .copied())
}

fn first_parent_n(repo: &Repo, commit: &Oid, n: usize) -> R<Option<Oid>> {
    let mut current = *commit;
    for _ in 0..n {
        match read_commit(&repo.store, &current)?.parents.first() {
            Some(parent) => current = *parent,
            None => return Ok(None),
        }
    }
    Ok(Some(current))
}

/// `oid` peeled to an object of kind `wanted` (`commit`, `tree`, `blob`); `None` when it cannot be.
pub fn peel(repo: &Repo, oid: &Oid, wanted: &str) -> R<Option<Oid>> {
    let Some(object) = repo.store.read(oid)? else {
        return Ok(None);
    };
    Ok(match (object.kind, wanted) {
        (Kind::Commit, "commit") | (Kind::Tree, "tree") | (Kind::Blob, "blob") => Some(*oid),
        (Kind::Commit, "tree") => Some(crate::commit::Commit::parse(&object.body)?.tree),
        (_, "commit" | "tree" | "blob") => None,
        (_, other) => {
            return Err(Fail::refuse(format!(
                "peeling to `{other}` is not in the contract"
            )))
        }
    })
}

fn resolve_base(repo: &Repo, base: &str) -> R<Option<Oid>> {
    let base = if base.is_empty() || base == "@" {
        "HEAD"
    } else {
        base
    };
    if let Some(oid) = Oid::from_hex(base) {
        return Ok(repo.store.exists(&oid).then_some(oid));
    }
    if let Some((_, oid)) = dwim_ref(repo, base)? {
        return Ok(Some(oid));
    }
    if (4..HEX_LEN).contains(&base.len()) && base.chars().all(|c| c.is_ascii_hexdigit()) {
        return match repo.store.resolve_prefix(&base.to_ascii_lowercase())? {
            Prefix::Unique(oid) => Ok(Some(oid)),
            Prefix::Ambiguous => Err(Fail::fatal(format!("short object ID {base} is ambiguous"))),
            Prefix::Missing => Ok(None),
        };
    }
    Ok(None)
}
