//! `git pack-refs --all`: write every ref into `packed-refs` and drop the loose files.
//! Every other form is refused.

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::refs;
use crate::repo::Repo;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut all = false;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("all", None) => all = true,
            other => return Err(unsupported("pack-refs", other)),
        }
    }
    if !all {
        return Err(Fail::refuse(
            "only `git pack-refs --all` is in the contract",
        ));
    }
    let repo = Repo::discover(cx)?;
    refs::pack_all(&repo)
}
