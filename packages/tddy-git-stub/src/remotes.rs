//! Local-path remotes (`#bazel-rust-2` 11/19): `remote`, `push`, `fetch`, `clone`, `ls-remote`.
//!
//! Only local paths (and `file://`) are in the contract. Any URL with a scheme other than
//! `file://`, `git@…` or `host:path` is refused loudly — the stub never spawns a transport.

use std::fs;
use std::path::{Path, PathBuf};

use crate::args::{unsupported, Args, Tok};
use crate::config::{ConfigFile, Key};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head;
use crate::oid::Oid;
use crate::paths::normalize;
use crate::refs::{self, is_valid_branch_name};
use crate::repo::Repo;
use crate::revparse;
use crate::store::write_atomically;
use crate::Subcommand;

pub(crate) fn run_cx(sub: Subcommand, cx: &Cx, args: &[String]) -> R<()> {
    match sub {
        Subcommand::Remote => remote(cx, args),
        Subcommand::Push => push(cx, args),
        Subcommand::Fetch => fetch(cx, args),
        Subcommand::Clone => clone(cx, args),
        Subcommand::LsRemote => ls_remote(cx, args),
        Subcommand::Pull => Err(Fail::refuse(
            "`git pull` is not in the contract: fetch, then merge (n16 owns merges)",
        )),
        _ => unreachable!("remotes handler saw {sub:?}"),
    }
}

/// Why `url` is not a local path, when it is not one.
fn refuse_url(url: &str) -> Option<String> {
    if let Some(rest) = url.strip_prefix("file://") {
        if rest.is_empty() {
            return Some(format!("URL '{url}' has no path"));
        }
        return None;
    }
    if let Some((scheme, _)) = url.split_once("://") {
        return Some(format!(
            "URL '{url}' uses scheme '{scheme}': only local paths and file:// are supported"
        ));
    }
    if url.starts_with("git@") {
        return Some(format!(
            "URL '{url}' looks like SSH: only local paths and file:// are supported"
        ));
    }
    if let Some(colon) = url.find(':') {
        let before = &url[..colon];
        if !before.contains('/') && !before.is_empty() {
            return Some(format!(
                "URL '{url}' looks like SSH (host:path): only local paths and file:// are supported"
            ));
        }
    }
    None
}

fn strip_file_scheme(url: &str) -> &str {
    url.strip_prefix("file://").unwrap_or(url)
}

/// `url.<base>.insteadOf` rewriting, longest match first, like git: a remote URL starting with
/// an insteadOf value is rewritten to the base plus the remainder. Unchanged when nothing matches.
fn apply_instead_of(repo: &Repo, url: &str) -> String {
    let mut rewritten = url.to_string();
    let mut longest = 0;
    let entries = repo
        .config
        .file
        .as_ref()
        .map(|f| f.entries())
        .unwrap_or_default();
    for (key, value) in entries {
        // `Key::parse` lowercases section and name, so `insteadOf` reads back as `insteadof`.
        if key.section != "url" || key.name != "insteadof" {
            continue;
        }
        let (Some(base), Some(prefix)) = (key.sub, value) else {
            continue;
        };
        if url.starts_with(&prefix) && prefix.len() > longest {
            longest = prefix.len();
            rewritten = format!("{base}{}", &url[prefix.len()..]);
        }
    }
    rewritten
}

/// A remote URL ready for transfer: insteadOf-rewritten, then refused unless it names a local
/// path or `file://`. Refusals name the rewritten URL (identical when nothing rewrote it).
fn resolve_transfer_url(repo: &Repo, url: &str, base: &Path) -> R<PathBuf> {
    let rewritten = apply_instead_of(repo, url);
    if let Some(why) = refuse_url(&rewritten) {
        return Err(Fail::refuse(why));
    }
    Ok(url_to_path(&rewritten, base))
}

/// `url` as a filesystem path, resolved against `base` when relative.
fn url_to_path(url: &str, base: &Path) -> PathBuf {
    let raw = strip_file_scheme(url);
    let path = Path::new(raw);
    if path.is_absolute() {
        normalize(path)
    } else {
        normalize(&base.join(path))
    }
}

/// The repository at `path`, discovered the way git finds one.
fn open_remote(cx: &Cx, path: &Path) -> R<Repo> {
    let cwd = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !cwd.exists() {
        return Err(Fail::fatal(format!(
            "repository '{}' does not exist",
            path.display()
        )));
    }
    let remote_cx = Cx {
        ctx: cx.ctx,
        globals: cx.globals,
        cwd,
    };
    Repo::discover(&remote_cx)
}

/// Copy every loose object from `src` to `dst` that `dst` is missing, returning how
/// many objects the destination now holds (the figure `clone` reports as progress).
fn copy_objects(src: &Repo, dst: &Repo) -> R<usize> {
    let from = src.common_dir.join("objects");
    let to = dst.common_dir.join("objects");
    let Ok(entries) = fs::read_dir(&from) else {
        return Ok(0);
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.len() != 2 || !name.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(files) = fs::read_dir(entry.path()) else {
            continue;
        };
        for file in files {
            let file = file?;
            let dest = to.join(&name).join(file.file_name());
            if dest.is_file() {
                continue;
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(file.path(), &dest)?;
        }
    }
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(&to) {
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let name = entry.file_name().to_string_lossy().to_string();
            if name.len() != 2 || !name.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            if let Ok(files) = fs::read_dir(entry.path()) {
                count += files.filter_map(Result::ok).count();
            }
        }
    }
    Ok(count)
}

fn remote_names(repo: &Repo) -> R<Vec<String>> {
    let mut names = Vec::new();
    if let Some(file) = &repo.config.file {
        for (key, _) in file.entries() {
            if key.section == "remote" {
                if let Some(sub) = &key.sub {
                    if !names.contains(sub) {
                        names.push(sub.clone());
                    }
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

fn remote(cx: &Cx, args: &[String]) -> R<()> {
    let mut verbose = false;
    let mut push_url = false;
    let mut rest: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('v') | Tok::Long("verbose", None) => verbose = true,
            // `set-url` and `get-url` take `--push` for the push URL, like git; any other
            // subcommand with it is a usage error.
            Tok::Long("push", None) => push_url = true,
            Tok::Pos(p) => rest.push(p),
            Tok::DashDash => rest.extend(a.rest()),
            other => return Err(unsupported("remote", other)),
        }
    }
    match rest.as_slice() {
        [] => {
            let repo = Repo::discover(cx)?;
            if verbose {
                for name in remote_names(&repo)? {
                    let url = repo
                        .config
                        .string(&format!("remote.{name}.url"))
                        .unwrap_or_default();
                    let fetch = apply_instead_of(&repo, &url);
                    let push = push_url_of(&repo, &name)
                        .map(|u| apply_instead_of(&repo, &u))
                        .unwrap_or_default();
                    cx.out(&format!("{name}\t{fetch} (fetch)\n"));
                    cx.out(&format!("{name}\t{push} (push)\n"));
                }
            } else {
                for name in remote_names(&repo)? {
                    cx.out(&format!("{name}\n"));
                }
            }
            Ok(())
        }
        ["-v"] | ["--verbose"] => {
            let repo = Repo::discover(cx)?;
            for name in remote_names(&repo)? {
                let url = repo
                    .config
                    .string(&format!("remote.{name}.url"))
                    .unwrap_or_default();
                let fetch = apply_instead_of(&repo, &url);
                let push = push_url_of(&repo, &name)
                    .map(|u| apply_instead_of(&repo, &u))
                    .unwrap_or_default();
                cx.out(&format!("{name}\t{fetch} (fetch)\n"));
                cx.out(&format!("{name}\t{push} (push)\n"));
            }
            Ok(())
        }
        ["add", ..] | ["remove", ..] | ["rm", ..] | ["rename", ..] if push_url => Err(Fail::Usage(
            "usage: `git remote --push` is only for set-url and get-url".into(),
        )),
        ["add", name, url] => remote_add(cx, name, url),
        ["remove", name] | ["rm", name] => remote_remove(cx, name),
        ["rename", old, new] => remote_rename(cx, old, new),
        ["set-url", name, url] => remote_set_url(cx, name, url, push_url),
        ["get-url", name] => {
            let repo = Repo::discover(cx)?;
            // `--push` answers the push URL, falling back to the fetch URL like git. Both are
            // rewritten through url.insteadOf, like git rewrites get-url.
            let key = if push_url {
                push_url_of(&repo, name)
            } else {
                repo.config.string(&format!("remote.{name}.url"))
            };
            match key {
                Some(url) => {
                    cx.out(&format!("{}\n", apply_instead_of(&repo, &url)));
                    Ok(())
                }
                None => Err(Fail::fatal(format!("No such remote '{name}'"))),
            }
        }
        [sub, ..]
            if *sub == "add"
                || *sub == "remove"
                || *sub == "rm"
                || *sub == "rename"
                || *sub == "set-url"
                || *sub == "get-url" =>
        {
            Err(Fail::Usage(format!("usage: git remote {sub} <args>")))
        }
        _ if verbose => {
            let repo = Repo::discover(cx)?;
            for name in remote_names(&repo)? {
                let url = repo
                    .config
                    .string(&format!("remote.{name}.url"))
                    .unwrap_or_default();
                let fetch = apply_instead_of(&repo, &url);
                let push = push_url_of(&repo, &name)
                    .map(|u| apply_instead_of(&repo, &u))
                    .unwrap_or_default();
                cx.out(&format!("{name}\t{fetch} (fetch)\n"));
                cx.out(&format!("{name}\t{push} (push)\n"));
            }
            Ok(())
        }
        _ => Err(Fail::refuse(format!(
            "`git remote {}` is not in the contract",
            rest.join(" ")
        ))),
    }
}

fn check_remote_name(name: &str) -> R<()> {
    if name.is_empty() || name.starts_with('-') || name.contains(|c: char| c.is_whitespace()) {
        return Err(Fail::fatal(format!("'{name}' is not a valid remote name")));
    }
    if !is_valid_branch_name(name) && name.contains('/') {
        return Err(Fail::fatal(format!("'{name}' is not a valid remote name")));
    }
    Ok(())
}

fn remote_add(cx: &Cx, name: &str, url: &str) -> R<()> {
    check_remote_name(name)?;
    // Any URL stores: like git, only the transfer refuses a non-local remote. A test points
    // `remote set-url` at the SSH destination the operator configured while `url.<base>.insteadOf`
    // rewrites it to the local path git really talks to.
    let repo = Repo::discover(cx)?;
    if repo.config.string(&format!("remote.{name}.url")).is_some() {
        return Err(Fail::fatal(format!("remote {name} already exists")));
    }
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    file.set(&Key::parse(&format!("remote.{name}.url")).unwrap(), url)?;
    let fetch_key = format!("remote.{name}.fetch");
    if repo.config.string(&fetch_key).is_none() {
        file.add(
            &Key::parse(&fetch_key).unwrap(),
            &format!("+refs/heads/*:refs/remotes/{name}/*"),
        )?;
    }
    file.save()
}

fn remote_remove(cx: &Cx, name: &str) -> R<()> {
    let repo = Repo::discover(cx)?;
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    let keys: Vec<String> = file
        .entries()
        .into_iter()
        .filter(|(k, _)| k.section == "remote" && k.sub.as_deref() == Some(name))
        .map(|(k, _)| k.text())
        .collect();
    if keys.is_empty() {
        return Err(Fail::fatal(format!("No such remote '{name}'")));
    }
    for key in keys {
        if let Some(parsed) = Key::parse(&key) {
            file.unset(&parsed);
        }
    }
    file.save()
}

fn remote_rename(cx: &Cx, old: &str, new: &str) -> R<()> {
    check_remote_name(new)?;
    let repo = Repo::discover(cx)?;
    if repo.config.string(&format!("remote.{old}.url")).is_none() {
        return Err(Fail::fatal(format!("No such remote '{old}'")));
    }
    if repo.config.string(&format!("remote.{new}.url")).is_some() {
        return Err(Fail::fatal(format!("remote {new} already exists")));
    }
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    let moved: Vec<(String, Vec<Option<String>>)> = file
        .entries()
        .into_iter()
        .filter(|(k, _)| k.section == "remote" && k.sub.as_deref() == Some(old))
        .map(|(k, _)| {
            let values = file.get_all(&k);
            (k.name.clone(), values)
        })
        .collect();
    for (name, _) in &moved {
        if let Some(old_key) = Key::parse(&format!("remote.{old}.{name}")) {
            file.unset(&old_key);
        }
    }
    for (name, values) in &moved {
        let Some(new_key) = Key::parse(&format!("remote.{new}.{name}")) else {
            continue;
        };
        for value in values {
            let value = value.clone().unwrap_or_default().replace(
                &format!("refs/remotes/{old}/"),
                &format!("refs/remotes/{new}/"),
            );
            file.add(&new_key, &value)?;
        }
    }
    file.save()?;
    for head_ref in refs::list(&repo, &format!("refs/remotes/{old}/"))? {
        if let Some(rest) = head_ref.name.strip_prefix(&format!("refs/remotes/{old}/")) {
            refs::write_direct(&repo, &format!("refs/remotes/{new}/{rest}"), &head_ref.oid)?;
            refs::delete(&repo, &head_ref.name)?;
        }
    }
    let mut branch_file = ConfigFile::load(&repo.common_dir.join("config"))?;
    let updates: Vec<Key> = branch_file
        .entries()
        .into_iter()
        .filter(|(k, v)| k.section == "branch" && k.name == "remote" && v.as_deref() == Some(old))
        .map(|(k, _)| k)
        .collect();
    for key in &updates {
        branch_file.set(key, new)?;
    }
    branch_file.save()?;
    Ok(())
}

fn remote_set_url(cx: &Cx, name: &str, url: &str, push: bool) -> R<()> {
    check_remote_name(name)?;
    // Any URL stores; the transfer refuses what is still remote after insteadOf (see remote_add).
    let repo = Repo::discover(cx)?;
    if repo.config.string(&format!("remote.{name}.url")).is_none() {
        return Err(Fail::fatal(format!("No such remote '{name}'")));
    }
    let key = if push {
        format!("remote.{name}.pushurl")
    } else {
        format!("remote.{name}.url")
    };
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    file.set(&Key::parse(&key).unwrap(), url)?;
    file.save()
}

/// The URL a push to `name` uses: its push URL when one is set, else its fetch URL, like git.
fn push_url_of(repo: &Repo, name: &str) -> Option<String> {
    repo.config
        .string(&format!("remote.{name}.pushurl"))
        .or_else(|| repo.config.string(&format!("remote.{name}.url")))
}

/// The transfer target a push to `name_or_url` uses: the push URL when one is set, else the
/// fetch URL. Fetch resolves its own URL inline in `fetch_remote`.
fn resolve_push_url(repo: &Repo, cx: &Cx, name_or_url: &str) -> R<(Option<String>, PathBuf)> {
    if let Some(url) = push_url_of(repo, name_or_url) {
        let base = repo
            .work_tree
            .clone()
            .unwrap_or_else(|| repo.common_dir.clone());
        return Ok((
            Some(name_or_url.to_string()),
            resolve_transfer_url(repo, &url, &base)?,
        ));
    }
    let base = repo.work_tree.clone().unwrap_or_else(|| cx.cwd.clone());
    Ok((None, resolve_transfer_url(repo, name_or_url, &base)?))
}

fn short_branch(spec: &str) -> String {
    spec.strip_prefix("refs/heads/").unwrap_or(spec).to_string()
}

fn push(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut upstream, mut force) = (false, false, false);
    // `--force-with-lease`: `Some(None)` is the bare form (expect the remote-tracking
    // value), `Some(Some(spec))` carries `<ref>:<expected>` (or just `<ref>`).
    let mut lease: Option<Option<String>> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Short('u') | Tok::Long("set-upstream", None) => upstream = true,
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Long("force-with-lease", value) => {
                lease = Some(value.map(str::to_string));
            }
            Tok::Long("dry-run", None) | Tok::Short('n') => {
                return Err(unsupported("push", Tok::Long("dry-run", None)))
            }
            Tok::Pos(p) => positional.push(p),
            Tok::DashDash => positional.extend(a.rest()),
            other => return Err(unsupported("push", other)),
        }
    }
    let _ = quiet;
    let repo = Repo::discover(cx)?;
    let (tracking_remote, remote_path) = match positional.as_slice() {
        [] => {
            let url = push_url_of(&repo, "origin").ok_or_else(|| {
                Fail::fatal("no configured push destination (no remote 'origin')")
            })?;
            let base = repo.work_tree.clone().unwrap_or_else(|| cx.cwd.clone());
            (
                Some("origin".to_string()),
                resolve_transfer_url(&repo, &url, &base)?,
            )
        }
        [only] => {
            if push_url_of(&repo, only).is_some() {
                let (name, path) = resolve_push_url(&repo, cx, only)?;
                (name, path)
            } else {
                let (_, path) = resolve_push_url(&repo, cx, only)?;
                (None, path)
            }
        }
        [name, specs @ ..] => {
            let _ = specs;
            let (tracking, path) = resolve_push_url(&repo, cx, name)?;
            (tracking, path)
        }
    };
    let specs: Vec<&str> = match positional.as_slice() {
        [] => vec![],
        [_only] => {
            if repo.config.string(&format!("remote.{_only}.url")).is_some() {
                vec![]
            } else {
                vec![_only]
            }
        }
        [_name, specs @ ..] => specs.to_vec(),
    };
    let remote_repo = open_remote(cx, &remote_path)?;
    if specs.is_empty() {
        let current = head::read(&repo)?;
        let Some(branch) = current.branch().map(str::to_string) else {
            return Err(Fail::fatal("push with no refspec on a detached HEAD"));
        };
        push_one(
            &repo,
            &remote_repo,
            tracking_remote.as_deref(),
            &branch,
            &branch,
            PushFlags {
                force,
                set_upstream: upstream,
                lease: &lease,
            },
        )?;
        return Ok(());
    }
    for spec in specs {
        let (src, dst, forced) = parse_push_spec(spec, force)?;
        match (src, dst) {
            (None, Some(dst)) => {
                delete_remote_ref(&repo, &remote_repo, tracking_remote.as_deref(), &dst)?
            }
            (None, None) => {
                return Err(Fail::Usage("push refspec ':' needs a destination".into()));
            }
            (Some(src), dst) => {
                let dst = dst.unwrap_or_else(|| short_branch(&src));
                push_one(
                    &repo,
                    &remote_repo,
                    tracking_remote.as_deref(),
                    &src,
                    &dst,
                    PushFlags {
                        force: forced,
                        set_upstream: upstream,
                        lease: &lease,
                    },
                )?;
            }
        }
    }
    Ok(())
}

fn parse_push_spec(spec: &str, default_force: bool) -> R<(Option<String>, Option<String>, bool)> {
    let (spec, forced) = match spec.strip_prefix('+') {
        Some(rest) => (rest, true),
        None => (spec, default_force),
    };
    if spec.contains('^') || spec.contains('~') || spec.contains('*') || spec.contains('?') {
        return Err(Fail::refuse(format!(
            "push refspec '{spec}' with patterns is not in the contract"
        )));
    }
    match spec.split_once(':') {
        Some((src, dst)) => {
            let src = if src.is_empty() {
                None
            } else {
                Some(src.to_string())
            };
            let dst = if dst.is_empty() {
                None
            } else {
                Some(short_branch(dst))
            };
            Ok((src, dst, forced))
        }
        None => Ok((Some(spec.to_string()), None, forced)),
    }
}

fn delete_remote_ref(
    local: &Repo,
    remote_repo: &Repo,
    tracking_remote: Option<&str>,
    dst: &str,
) -> R<()> {
    let full = if dst.starts_with("refs/") {
        dst.to_string()
    } else {
        format!("refs/heads/{dst}")
    };
    refs::delete(remote_repo, &full)?;
    if let Some(remote) = tracking_remote {
        let branch = full.strip_prefix("refs/heads/").unwrap_or(&full);
        let _ = refs::delete(local, &format!("refs/remotes/{remote}/{branch}"));
    }
    Ok(())
}

/// The lease check of `--force-with-lease`: the ref it names must still hold the
/// expected id on the remote — the caller's own remote-tracking value for the bare
/// form, the named id (or required absence, for an empty expectation) otherwise.
/// A mismatch rejects the push the way git reports it, exit 1, nothing written.
fn check_lease(
    local: &Repo,
    remote_repo: &Repo,
    tracking_remote: Option<&str>,
    dst_full: &str,
    lease: &Option<String>,
) -> R<()> {
    let reject = || {
        Fail::Raw(
            1,
            " ! [rejected]        (stale info)\nerror: failed to push some refs\n".to_string(),
        )
    };
    let (lease_ref, expected) = match lease {
        None => {
            // The bare form expects whatever the remote-tracking ref last saw.
            let Some(remote) = tracking_remote else {
                return Err(reject());
            };
            let branch = dst_full.strip_prefix("refs/heads/").unwrap_or(dst_full);
            let seen = refs::resolve(local, &format!("refs/remotes/{remote}/{branch}"))?;
            (dst_full.to_string(), seen)
        }
        Some(spec) => match spec.split_once(':') {
            Some((name, value)) => {
                let full = if name.starts_with("refs/") {
                    name.to_string()
                } else {
                    format!("refs/heads/{name}")
                };
                let expected = if value.is_empty() {
                    None
                } else {
                    Some(
                        Oid::from_hex(value)
                            .ok_or_else(|| Fail::fatal(format!("invalid lease value '{value}'")))?,
                    )
                };
                (full, expected)
            }
            None => {
                let full = if spec.starts_with("refs/") {
                    spec.clone()
                } else {
                    format!("refs/heads/{spec}")
                };
                let seen = match tracking_remote {
                    Some(remote) => {
                        let branch = full.strip_prefix("refs/heads/").unwrap_or(&full);
                        refs::resolve(local, &format!("refs/remotes/{remote}/{branch}"))?
                    }
                    None => None,
                };
                (full, seen)
            }
        },
    };
    let actual = refs::resolve(remote_repo, &lease_ref)?;
    if actual != expected {
        return Err(reject());
    }
    Ok(())
}

struct PushFlags<'a> {
    force: bool,
    set_upstream: bool,
    lease: &'a Option<Option<String>>,
}

fn push_one(
    local: &Repo,
    remote_repo: &Repo,
    tracking_remote: Option<&str>,
    src: &str,
    dst_branch: &str,
    flags: PushFlags<'_>,
) -> R<()> {
    let src_oid = revparse::resolve_commit(local, src)?
        .ok_or_else(|| Fail::fatal(format!("src refspec {src} does not match any")))?;
    let _ = copy_objects(local, remote_repo)?;
    let dst_full = format!("refs/heads/{dst_branch}");
    let existing = refs::resolve(remote_repo, &dst_full)?;
    let force = flags.force || flags.lease.is_some();
    if let Some(lease) = flags.lease {
        check_lease(local, remote_repo, tracking_remote, &dst_full, lease)?;
    }
    if let Some(old) = existing {
        if old != src_oid && !force {
            let is_ff = crate::walk::is_ancestor(remote_repo, &old, &src_oid)?;
            if !is_ff {
                return Err(Fail::fatal(format!(
                    "non-fast-forward push to {dst_branch} (use --force)"
                )));
            }
        }
    }
    if !remote_repo.is_bare() {
        if let Ok(head) = head::read(remote_repo) {
            if head.branch() == Some(dst_branch) && existing != Some(src_oid) {
                return Err(Fail::fatal(format!(
                    "refusing to update checked out branch: {dst_full}"
                )));
            }
        }
    }
    refs::write_direct(remote_repo, &dst_full, &src_oid)?;
    if let Some(remote) = tracking_remote {
        let _ = refs::write_direct(
            local,
            &format!("refs/remotes/{remote}/{dst_branch}"),
            &src_oid,
        );
    }
    if flags.set_upstream {
        if let Some(remote) = tracking_remote {
            let branch = if src == "HEAD" {
                match head::read(local)? {
                    head::Head::Branch { name, .. } => name
                        .strip_prefix("refs/heads/")
                        .unwrap_or(&name)
                        .to_string(),
                    head::Head::Detached(_) => String::new(),
                }
            } else {
                short_branch(src)
            };
            if !branch.is_empty() && is_valid_branch_name(&branch) {
                let mut file = ConfigFile::load(&local.common_dir.join("config"))?;
                file.set(
                    &Key::parse(&format!("branch.{branch}.remote")).unwrap(),
                    remote,
                )?;
                file.set(
                    &Key::parse(&format!("branch.{branch}.merge")).unwrap(),
                    &format!("refs/heads/{dst_branch}"),
                )?;
                file.save()?;
            }
        }
    }
    Ok(())
}

fn fetch(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut all, mut force, mut prune) = (false, false, false, false);
    let mut upload_pack: Option<String> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("all", None) => all = true,
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Short('p') | Tok::Long("prune", None) => prune = true,
            Tok::Long("upload-pack", v) => {
                upload_pack = Some(a.long_value("upload-pack", v)?.to_string())
            }
            Tok::Pos(p) => positional.push(p),
            Tok::DashDash => positional.extend(a.rest()),
            other => return Err(unsupported("fetch", other)),
        }
    }
    let _ = (quiet, force, prune);
    let repo = Repo::discover(cx)?;
    if all {
        if !positional.is_empty() {
            return Err(Fail::Usage("fetch --all takes no remote".into()));
        }
        for name in remote_names(&repo)? {
            fetch_remote(cx, &repo, &name, &[], upload_pack.as_deref())?;
        }
        return Ok(());
    }
    let (remote_name, specs) = match positional.as_slice() {
        [] => ("origin".to_string(), vec![]),
        [only] => {
            if repo.config.string(&format!("remote.{only}.url")).is_some() {
                (only.to_string(), vec![])
            } else {
                ("origin".to_string(), vec![*only])
            }
        }
        [name, specs @ ..] => (name.to_string(), specs.to_vec()),
    };
    fetch_remote(cx, &repo, &remote_name, &specs, upload_pack.as_deref())
}

fn fetch_remote(
    cx: &Cx,
    repo: &Repo,
    remote_name: &str,
    specs: &[&str],
    upload_pack_flag: Option<&str>,
) -> R<()> {
    let base = repo.work_tree.clone().unwrap_or_else(|| cx.cwd.clone());
    let (url, tracking_remote) = match repo.config.string(&format!("remote.{remote_name}.url")) {
        Some(url) => (url, Some(remote_name)),
        // A positional path serves as its own remote (`git fetch <path> <refspec>`);
        // an unknown name fails the way git fails it. insteadOf applies to it like any URL.
        None => {
            let rewritten = apply_instead_of(repo, remote_name);
            if open_remote(cx, &url_to_path(&rewritten, &base)).is_ok() {
                (rewritten, None)
            } else {
                return Err(Fail::fatal(format!(
                    "'{remote_name}' does not appear to be a git repository"
                )));
            }
        }
    };
    let remote_path = resolve_transfer_url(repo, &url, &base)?;
    let remote_repo = open_remote(cx, &remote_path)?;
    let upload_pack = upload_pack_flag.map(str::to_string).or_else(|| {
        repo.config
            .string(&format!("remote.{remote_name}.uploadpack"))
    });
    if let Some(prog) = upload_pack {
        run_upload_pack(cx, &prog, &remote_path)?;
    }
    let _ = copy_objects(&remote_repo, repo)?;
    if specs.is_empty() {
        if let Some(tracking_name) = tracking_remote {
            for head_ref in refs::list(&remote_repo, "refs/heads/")? {
                let short = head_ref
                    .name
                    .strip_prefix("refs/heads/")
                    .unwrap_or(&head_ref.name);
                let tracking = format!("refs/remotes/{tracking_name}/{short}");
                refs::write_direct(repo, &tracking, &head_ref.oid)?;
            }
        }
        return Ok(());
    }
    for spec in specs {
        let (src, dst) = match spec.strip_prefix('+').unwrap_or(spec).split_once(':') {
            Some((src, dst)) => (src, Some(dst)),
            None => (spec.strip_prefix('+').unwrap_or(spec), None),
        };
        if src.is_empty() {
            return Err(Fail::Usage("fetch refspec needs a source".into()));
        }
        let full = if src.starts_with("refs/") {
            src.to_string()
        } else {
            format!("refs/heads/{src}")
        };
        let label = full.strip_prefix("refs/heads/").unwrap_or(&full);
        if let Some(oid) = refs::resolve(&remote_repo, &full)? {
            match dst {
                Some(dst) if !dst.is_empty() => {
                    let dst_full = if dst.starts_with("refs/") {
                        dst.to_string()
                    } else {
                        format!("refs/heads/{dst}")
                    };
                    refs::write_direct(repo, &dst_full, &oid)?;
                }
                _ => {
                    if full.starts_with("refs/heads/") {
                        if let Some(tracking_name) = tracking_remote {
                            let tracking = format!("refs/remotes/{tracking_name}/{label}");
                            refs::write_direct(repo, &tracking, &oid)?;
                        }
                    }
                }
            }
            let fetch_head = repo.git_path("FETCH_HEAD");
            let line = format!("{oid}\tbranch '{label}' of {url}\n");
            write_atomically(&fetch_head, line.as_bytes())?;
        } else {
            return Err(Fail::fatal(format!("couldn't find remote ref {src}")));
        }
    }
    Ok(())
}

/// Run a configured upload-pack program and wait for it, the way `git fetch` serves a local
/// remote through `remote.<name>.uploadpack` (or `--upload-pack`). A program that blocks
/// blocks the fetch, so the remote-git bound kills it; a non-zero exit fails the fetch the
/// way git does; exit 0 falls through to the local transfer below.
fn run_upload_pack(cx: &Cx, prog: &str, remote_path: &Path) -> R<()> {
    use std::process::{Command, Stdio};
    // A bare command name resolves on PATH; anything else is a path, relative to the
    // invocation directory, falling back to the shell when it is not directly executable.
    let mut child = if !prog.contains('/') {
        let mut cmd = Command::new(prog);
        cmd.arg(remote_path);
        cmd
    } else {
        let prog_path = url_to_path(prog, &cx.cwd);
        if prog_path.is_file() && is_executable(&prog_path) {
            let mut cmd = Command::new(&prog_path);
            cmd.arg(remote_path);
            cmd
        } else {
            let mut cmd = Command::new("/bin/sh");
            cmd.arg("-c")
                .arg(format!("{prog} {}", remote_path.display()));
            cmd
        }
    };
    child
        .current_dir(&cx.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &cx.ctx.env {
        child.env(k, v);
    }
    let output = child
        .output()
        .map_err(|e| Fail::fatal(format!("cannot run upload-pack '{prog}': {e}")))?;
    if !output.status.success() {
        return Err(Fail::fatal(
            "Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

fn ls_remote(cx: &Cx, args: &[String]) -> R<()> {
    let mut heads_only = false;
    let mut tags_only = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('h') | Tok::Long("heads", None) => heads_only = true,
            Tok::Short('t') | Tok::Long("tags", None) => tags_only = true,
            Tok::Short('q') | Tok::Long("quiet", None) => {}
            Tok::Pos(p) => positional.push(p),
            Tok::DashDash => positional.extend(a.rest()),
            other => return Err(unsupported("ls-remote", other)),
        }
    }
    let (remote_name_or_url, patterns) = match positional.as_slice() {
        [] => ("origin".to_string(), vec![]),
        [only] => (only.to_string(), vec![]),
        [name, pats @ ..] => (name.to_string(), pats.to_vec()),
    };
    let repo_opt = Repo::try_discover(cx)?;
    let remote_path = match &repo_opt {
        Some(repo) => {
            if let Some(url) = repo
                .config
                .string(&format!("remote.{remote_name_or_url}.url"))
            {
                let base = repo.work_tree.clone().unwrap_or_else(|| cx.cwd.clone());
                resolve_transfer_url(repo, &url, &base)?
            } else {
                let base = repo.work_tree.clone().unwrap_or_else(|| cx.cwd.clone());
                resolve_transfer_url(repo, &remote_name_or_url, &base)?
            }
        }
        None => {
            if let Some(why) = refuse_url(&remote_name_or_url) {
                return Err(Fail::refuse(why));
            }
            url_to_path(&remote_name_or_url, &cx.cwd)
        }
    };
    let remote_repo = open_remote(cx, &remote_path)?;
    let mut refs_out = refs::list(&remote_repo, "refs/")?;
    if heads_only {
        refs_out.retain(|r| r.name.starts_with("refs/heads/"));
    }
    if tags_only {
        refs_out.retain(|r| r.name.starts_with("refs/tags/"));
    }
    if !patterns.is_empty() {
        let mut kept = Vec::new();
        for pat in &patterns {
            let full = if pat.starts_with("refs/") {
                pat.to_string()
            } else {
                format!("refs/heads/{pat}")
            };
            for r in &refs_out {
                if r.name == full || r.name == *pat {
                    kept.push(r.clone());
                }
            }
        }
        refs_out = kept;
    }
    if let Ok(head) = head::read(&remote_repo) {
        if let Some(oid) = head.oid() {
            cx.out(&format!("{oid}\tHEAD\n"));
        }
    }
    for r in refs_out {
        cx.out(&format!("{}\t{}\n", r.oid, r.name));
    }
    Ok(())
}

fn clone(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut bare) = (false, false);
    let mut branch: Option<String> = None;
    let mut origin_name = "origin".to_string();
    let mut no_checkout = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("progress", None) | Tok::Long("no-progress", None) => {}
            Tok::Long("bare", None) => bare = true,
            Tok::Short('b') => branch = Some(a.short_value('b')?.to_string()),
            Tok::Long("branch", v) => branch = Some(a.long_value("branch", v)?.to_string()),
            Tok::Short('o') => origin_name = a.short_value('o')?.to_string(),
            Tok::Long("origin", v) => origin_name = a.long_value("origin", v)?.to_string(),
            Tok::Long("no-checkout", None) => no_checkout = true,
            Tok::Pos(p) => positional.push(p),
            Tok::DashDash => positional.extend(a.rest()),
            other => return Err(unsupported("clone", other)),
        }
    }
    let _ = quiet;
    let (src, dst_arg) = match positional.as_slice() {
        [src] => (*src, None),
        [src, dst] => (*src, Some(*dst)),
        _ => {
            return Err(Fail::Usage(
                "usage: git clone [<options>] <src> [<dst>]".into(),
            ))
        }
    };
    if let Some(why) = refuse_url(src) {
        return Err(Fail::refuse(why));
    }
    let src_path = url_to_path(src, &cx.cwd);
    let remote_repo = open_remote(cx, &src_path)?;
    let dst_path = match dst_arg {
        Some(dst) => {
            let p = Path::new(dst);
            if p.is_absolute() {
                normalize(p)
            } else {
                normalize(&cx.cwd.join(p))
            }
        }
        None => {
            let base = src_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "repo".to_string());
            let base = base.strip_suffix(".git").unwrap_or(&base).to_string();
            normalize(&cx.cwd.join(base))
        }
    };
    if dst_path.exists() {
        let is_empty = dst_path.is_dir()
            && fs::read_dir(&dst_path)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false);
        if !is_empty {
            return Err(Fail::fatal(format!(
                "destination path '{}' already exists and is not an empty directory",
                dst_path.display()
            )));
        }
    }
    if !quiet {
        cx.err(&format!("Cloning into '{}'...\n", dst_path.display()));
    }
    fs::create_dir_all(&dst_path)?;
    let dst_canon = dst_path.canonicalize().unwrap_or(dst_path.clone());
    let (git_dir, work_tree) = if bare {
        (dst_canon.clone(), None)
    } else {
        (dst_canon.join(".git"), Some(dst_canon.clone()))
    };
    init_like(&git_dir, bare)?;
    let dst_cx = Cx {
        ctx: cx.ctx,
        globals: cx.globals,
        cwd: dst_canon.clone(),
    };
    let dst_repo = Repo::open(&dst_cx, git_dir.clone(), work_tree.clone())?;
    let objects = copy_objects(&remote_repo, &dst_repo)?;
    if !quiet {
        cx.err(&format!("remote: Enumerating objects: {objects}, done.\n"));
        cx.err(&format!(
            "remote: Counting objects: 100% ({objects}/{objects}), done.\n"
        ));
        cx.err(&format!(
            "Receiving objects: 100% ({objects}/{objects}), done.\n"
        ));
        cx.err("Resolving deltas: 100% (0/0), done.\n");
    }
    let remote_head = head::read(&remote_repo).ok();
    let head_branch = match (branch, remote_head) {
        (Some(b), _) => b,
        (None, Some(head::Head::Branch { name, .. })) => name
            .strip_prefix("refs/heads/")
            .unwrap_or(&name)
            .to_string(),
        (None, _) => "main".to_string(),
    };
    let head_oid =
        refs::resolve(&remote_repo, &format!("refs/heads/{head_branch}"))?.or_else(|| {
            refs::list(&remote_repo, "refs/heads/")
                .ok()
                .and_then(|mut v| v.pop().map(|r| r.oid))
        });
    for head_ref in refs::list(&remote_repo, "refs/heads/")? {
        let short = head_ref
            .name
            .strip_prefix("refs/heads/")
            .unwrap_or(&head_ref.name);
        if bare {
            refs::write_direct(&dst_repo, &head_ref.name, &head_ref.oid)?;
        } else {
            let tracking = format!("refs/remotes/{origin_name}/{short}");
            refs::write_direct(&dst_repo, &tracking, &head_ref.oid)?;
        }
    }
    if bare {
        if let Some(oid) = head_oid {
            let _ = oid;
        }
        let head_text = match head::read(&remote_repo).ok() {
            Some(head::Head::Branch { name, .. }) => format!("ref: {name}\n"),
            Some(head::Head::Detached(oid)) => format!("{oid}\n"),
            None => format!("ref: refs/heads/{head_branch}\n"),
        };
        write_atomically(&git_dir.join("HEAD"), head_text.as_bytes())?;
    } else if let Some(oid) = head_oid {
        let local_head = format!("refs/heads/{head_branch}");
        refs::write_direct(&dst_repo, &local_head, &oid)?;
        write_atomically(
            &git_dir.join("HEAD"),
            format!("ref: {local_head}\n").as_bytes(),
        )?;
        if !no_checkout {
            checkout_head_tree(&dst_repo, &oid)?;
        }
    }
    let mut file = ConfigFile::load(&dst_repo.common_dir.join("config"))?;
    file.set(
        &Key::parse(&format!("remote.{origin_name}.url")).unwrap(),
        src,
    )?;
    file.add(
        &Key::parse(&format!("remote.{origin_name}.fetch")).unwrap(),
        &format!("+refs/heads/*:refs/remotes/{origin_name}/*"),
    )?;
    if !bare {
        if let Some(oid) = head_oid {
            let _ = oid;
            file.set(
                &Key::parse(&format!("branch.{head_branch}.remote")).unwrap(),
                &origin_name,
            )?;
            file.set(
                &Key::parse(&format!("branch.{head_branch}.merge")).unwrap(),
                &format!("refs/heads/{head_branch}"),
            )?;
        }
    }
    file.save()?;
    if !quiet {
        cx.err("done.\n");
    }
    Ok(())
}

fn init_like(git_dir: &Path, bare: bool) -> R<()> {
    for dir in [
        "hooks",
        "info",
        "objects/info",
        "objects/pack",
        "refs/heads",
        "refs/tags",
    ] {
        fs::create_dir_all(git_dir.join(dir))?;
    }
    let mut config = String::from("[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n");
    config.push_str(&format!("\tbare = {bare}\n"));
    if !bare {
        config.push_str("\tlogallrefupdates = true\n");
    }
    write_atomically(&git_dir.join("config"), config.as_bytes())?;
    write_atomically(&git_dir.join("HEAD"), "ref: refs/heads/main\n".as_bytes())?;
    Ok(())
}

fn checkout_head_tree(repo: &Repo, oid: &crate::oid::Oid) -> R<()> {
    use crate::head::commit_flat;
    use crate::index;
    use crate::tree::Flat;
    let new_flat = commit_flat(repo, oid)?;
    let mut idx = Flat::new();
    crate::checkout::switch_tree(repo, &Flat::new(), &new_flat, &mut idx, true)?;
    index::save(repo, &idx)?;
    Ok(())
}
