//! `git for-each-ref [--format=<f>] [--sort=<key>]… [--count=<n>] [<pattern>…]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::refformat::{self, RefContext};
use crate::refs;
use crate::repo::Repo;
use crate::wildmatch::fnmatch;

const DEFAULT_FORMAT: &str = "%(objectname) %(objecttype)\t%(refname)";

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut format = DEFAULT_FORMAT.to_string();
    let mut sort: Vec<String> = Vec::new();
    let mut count: Option<usize> = None;
    let mut patterns: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("format", v) => format = a.long_value("format", v)?.to_string(),
            Tok::Long("sort", v) => sort.push(a.long_value("sort", v)?.to_string()),
            Tok::Long("count", v) => {
                let text = a.long_value("count", v)?;
                count = Some(
                    text.parse()
                        .map_err(|_| Fail::fatal(format!("invalid --count argument: `{text}`")))?,
                );
            }
            Tok::Pos(p) => patterns.push(p.to_string()),
            other => return Err(unsupported("for-each-ref", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let listed: Vec<_> = refs::list(&repo, "refs/")?
        .into_iter()
        .filter(|r| matches_patterns(&r.name, &patterns))
        .collect();
    let rc = RefContext {
        repo: &repo,
        head_ref: refformat::head_ref(&repo)?,
    };
    let mut rows = refformat::load_rows(&repo, listed)?;
    refformat::sort(&mut rows, &sort, &rc)?;
    if let Some(n) = count {
        rows.truncate(n);
    }
    for row in &rows {
        cx.out(&format!("{}\n", refformat::expand(&format, row, &rc)?));
    }
    Ok(())
}

/// git's for-each-ref patterns: a leading path prefix, or a wildcard match of the whole name.
pub fn matches_patterns(name: &str, patterns: &[String]) -> bool {
    patterns.is_empty()
        || patterns.iter().any(|p| {
            let p = p.trim_end_matches('/');
            name == p
                || name
                    .strip_prefix(p)
                    .is_some_and(|rest| rest.starts_with('/'))
                || fnmatch(p, name, true)
        })
}
