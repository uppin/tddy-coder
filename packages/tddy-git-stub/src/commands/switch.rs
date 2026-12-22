//! `git switch [-c|-C <new>] [--orphan <new>] [-d|--detach] [-f] [-q] [--ignore-other-worktrees]
//! [<branch>|<start>]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head;
use crate::repo::Repo;
use crate::revparse::resolve_commit;

use super::checkout::{perform, Move, Target};

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut force, mut quiet, mut detach, mut ignore_other) = (false, false, false, false);
    let mut create: Option<(String, bool)> = None;
    let mut orphan: Option<String> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Short('f') | Tok::Long("force" | "discard-changes", None) => force = true,
            Tok::Short('d') | Tok::Long("detach", None) => detach = true,
            Tok::Long("ignore-other-worktrees", None) => ignore_other = true,
            Tok::Short('c') => create = Some((a.short_value('c')?.to_string(), false)),
            Tok::Short('C') => create = Some((a.short_value('C')?.to_string(), true)),
            Tok::Long("create", v) => {
                create = Some((a.long_value("create", v)?.to_string(), false))
            }
            Tok::Long("force-create", v) => {
                create = Some((a.long_value("force-create", v)?.to_string(), true))
            }
            Tok::Long("orphan", v) => orphan = Some(a.long_value("orphan", v)?.to_string()),
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("switch", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let commit = |spec: &str| {
        resolve_commit(&repo, spec)?
            .ok_or_else(|| Fail::fatal(format!("invalid reference: {spec}")))
    };
    let target = if let Some(name) = orphan {
        Target::Orphan { name, clear: true }
    } else if let Some((name, reset)) = create {
        let start = positional.first().map(|s| commit(s)).transpose()?;
        Target::Create { name, start, reset }
    } else if detach {
        let oid = match positional.first() {
            Some(spec) => commit(spec)?,
            None => head::read(&repo)?
                .oid()
                .ok_or_else(|| Fail::fatal("You are on a branch yet to be born"))?,
        };
        Target::Detach(oid)
    } else {
        match positional.as_slice() {
            [name] => Target::Existing(name.to_string()),
            _ => return Err(Fail::Usage("missing branch or commit argument".into())),
        }
    };
    perform(
        cx,
        &repo,
        Move {
            target,
            force,
            quiet,
            ignore_other_worktrees: ignore_other,
            advice: false,
        },
    )
}
