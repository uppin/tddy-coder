//! `git config` on the repository's own file: get, set, `--get`, `--get-all`, `--add`, `--unset`,
//! `--list`. `--global`, `--system`, `--file` and everything else are refused: the stub never
//! reads or writes a config outside the repository.

use crate::args::{unsupported, Args, Tok};
use crate::config::{parse_bool, Config, ConfigFile, Key};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::repo::Repo;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Auto,
    Get,
    GetAll,
    Add,
    Set,
    Unset,
    UnsetAll,
    List,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut action, mut local, mut as_bool) = (Action::Auto, false, false);
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("local", None) => local = true,
            Tok::Long("get", None) => action = Action::Get,
            Tok::Long("get-all", None) => action = Action::GetAll,
            Tok::Long("add", None) => action = Action::Add,
            Tok::Long("unset", None) => action = Action::Unset,
            Tok::Long("unset-all", None) => action = Action::UnsetAll,
            Tok::Short('l') | Tok::Long("list", None) => action = Action::List,
            Tok::Long("bool", None) => as_bool = true,
            Tok::Long("type", Some("bool")) => as_bool = true,
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("config", other)),
        }
    }
    let repo = Repo::try_discover(cx)?;
    if action == Action::List {
        return list(cx, repo.as_ref(), &positional);
    }
    let Some(name) = positional.first() else {
        return Err(Fail::refuse("`git config` without a key prints usage"));
    };
    let key = Key::parse(name)
        .ok_or_else(|| Fail::Error(1, format!("key does not contain a section: {name}")))?;
    let value = positional.get(1).copied();
    if positional.len() > 2 {
        return Err(Fail::refuse(
            "a value pattern for `git config` is not in the contract",
        ));
    }
    let action = match (action, value) {
        (Action::Auto, None) => Action::Get,
        (Action::Auto, Some(_)) => Action::Set,
        (other, _) => other,
    };
    match (action, value) {
        (Action::Get | Action::GetAll, None) => get(
            cx,
            repo.as_ref(),
            &key,
            local,
            action == Action::GetAll,
            as_bool,
        ),
        (Action::Unset | Action::UnsetAll, None) => unset(repo, &key, action == Action::UnsetAll),
        (Action::Set, Some(v)) => write(repo, &key, v, as_bool, true),
        (Action::Add, Some(v)) => write(repo, &key, v, as_bool, false),
        _ => Err(Fail::refuse(
            "this form of `git config` is not in the contract",
        )),
    }
}

fn effective(repo: Option<&Repo>, cx: &Cx, local: bool) -> R<Config> {
    let overrides: &[(String, String)] = if local { &[] } else { &cx.globals.config };
    let file = match repo {
        Some(r) => Some(ConfigFile::load(&r.common_dir.join("config"))?),
        None => None,
    };
    Config::new(overrides, file)
}

fn get(cx: &Cx, repo: Option<&Repo>, key: &Key, local: bool, all: bool, as_bool: bool) -> R<()> {
    let config = effective(repo, cx, local)?;
    let mut values = config.all(&key.text());
    if values.is_empty() {
        return Err(Fail::Silent(1));
    }
    if !all {
        values = vec![values.pop().unwrap_or(None)];
    }
    for value in values {
        let text = match (as_bool, value) {
            (true, v) => match parse_bool(v.as_deref()) {
                Some(b) => b.to_string(),
                None => {
                    return Err(Fail::fatal(format!(
                        "bad boolean config value '{}' for '{}'",
                        v.unwrap_or_default(),
                        key.text()
                    )))
                }
            },
            (false, v) => v.unwrap_or_default(),
        };
        cx.out(&format!("{text}\n"));
    }
    Ok(())
}

fn write(repo: Option<Repo>, key: &Key, value: &str, as_bool: bool, replace: bool) -> R<()> {
    let repo = repo.ok_or_else(|| Fail::fatal("not in a git directory"))?;
    let value = if as_bool {
        match parse_bool(Some(value)) {
            Some(b) => b.to_string(),
            None => {
                return Err(Fail::fatal(format!(
                    "bad boolean config value '{value}' for '{}'",
                    key.text()
                )))
            }
        }
    } else {
        value.to_string()
    };
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    if replace {
        file.set(key, &value)?;
    } else {
        file.add(key, &value)?;
    }
    file.save()
}

fn unset(repo: Option<Repo>, key: &Key, all: bool) -> R<()> {
    let repo = repo.ok_or_else(|| Fail::fatal("not in a git directory"))?;
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    let existing = file.get_all(key).len();
    if existing == 0 {
        return Err(Fail::Silent(5));
    }
    if existing > 1 && !all {
        return Err(Fail::Raw(
            5,
            format!("warning: {} has multiple values\n", key.text()),
        ));
    }
    file.unset(key);
    file.save()
}

fn list(cx: &Cx, repo: Option<&Repo>, extra: &[&str]) -> R<()> {
    if !extra.is_empty() {
        return Err(Fail::refuse("`git config --list` takes no key"));
    }
    if let Some(repo) = repo {
        if let Some(file) = &repo.config.file {
            for (key, value) in file.entries() {
                cx.out(&format!("{}={}\n", key.text(), value.unwrap_or_default()));
            }
        }
    }
    for (key, value) in &cx.globals.config {
        cx.out(&format!("{key}={value}\n"));
    }
    Ok(())
}
