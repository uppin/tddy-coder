//! One module per subcommand. Each takes the invocation and its arguments, matches the arguments
//! against its own allow-list of flags, and refuses everything else.

mod add;
mod branch;
mod cat_file;
mod checkout;
mod clean;
mod commit;
mod config;
mod count_objects;
mod for_each_ref;
mod init;
pub(crate) mod log;
mod ls_files;
mod ls_tree;
mod mv;
mod pack_refs;
mod read_tree;
mod reset;
mod rev_parse;
mod rm;
mod show_ref;
pub(crate) mod status;
mod switch;
mod symbolic_ref;
mod tree_plumbing;
mod update_index;
mod update_ref;
pub(crate) mod util;
mod worktree;

use crate::cx::Cx;
use crate::fail::R;
use crate::Subcommand;

pub(crate) use log::unknown_revision;

pub fn run(sub: Subcommand, cx: &Cx, args: &[String]) -> R<()> {
    match sub {
        Subcommand::Init => init::run(cx, args),
        Subcommand::Config => config::run(cx, args),
        Subcommand::Add => add::run(cx, args),
        Subcommand::Commit => commit::run(cx, args),
        Subcommand::RevParse => rev_parse::run(cx, args),
        Subcommand::Branch => branch::run(cx, args),
        Subcommand::Checkout => checkout::run(cx, args),
        Subcommand::Switch => switch::run(cx, args),
        Subcommand::Status => status::run(cx, args),
        Subcommand::Log => log::run_log(cx, args),
        Subcommand::Show => log::run_show(cx, args),
        Subcommand::SymbolicRef => symbolic_ref::run(cx, args),
        Subcommand::ForEachRef => for_each_ref::run(cx, args),
        Subcommand::UpdateRef => update_ref::run(cx, args),
        Subcommand::UpdateIndex => update_index::run(cx, args),
        Subcommand::PackRefs => pack_refs::run(cx, args),
        Subcommand::CountObjects => count_objects::run(cx, args),
        Subcommand::ShowRef => show_ref::run(cx, args),
        Subcommand::CatFile => cat_file::run(cx, args),
        Subcommand::LsFiles => ls_files::run(cx, args),
        Subcommand::LsTree => ls_tree::run(cx, args),
        Subcommand::WriteTree => tree_plumbing::write_tree(cx, args),
        Subcommand::CommitTree => tree_plumbing::commit_tree(cx, args),
        Subcommand::Reset => reset::run(cx, args),
        Subcommand::Clean => clean::run(cx, args),
        Subcommand::Mv => mv::run(cx, args),
        Subcommand::Rm => rm::run(cx, args),
        Subcommand::ReadTree => read_tree::run(cx, args),
        Subcommand::Worktree => worktree::run(cx, args),
        Subcommand::Diff
        | Subcommand::Apply
        | Subcommand::CheckIgnore
        | Subcommand::RevList
        | Subcommand::MergeBase
        | Subcommand::DiffTree => crate::diffs::run_cx(sub, cx, args),
        Subcommand::Merge | Subcommand::MergeTree | Subcommand::Rebase | Subcommand::Stash => {
            crate::merges::run_cx(sub, cx, args)
        }
        Subcommand::Remote
        | Subcommand::Push
        | Subcommand::Fetch
        | Subcommand::Clone
        | Subcommand::LsRemote
        | Subcommand::Pull => crate::remotes::run_cx(sub, cx, args),
    }
}
