//! `git init [-q] [--bare] [-b <name>] [<directory>]`

use std::fs;
use std::path::Path;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::refs::is_valid_branch_name;
use crate::repo::is_git_dir;
use crate::store::write_atomically;

const EXCLUDE: &str = "# git ls-files --others --exclude-from=.git/info/exclude\n# Lines that start with '#' are comments.\n# For a project mostly in C, the following would be a good set of\n# exclude patterns (uncomment them if you want to use them):\n# *.[oa]\n# *~\n";
const DESCRIPTION: &str =
    "Unnamed repository; edit this file 'description' to name the repository.\n";

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut bare) = (false, false);
    let mut branch: Option<String> = None;
    let mut directory: Option<&str> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("bare", None) => bare = true,
            Tok::Short('b') => branch = Some(a.short_value('b')?.to_string()),
            Tok::Long("initial-branch", v) => {
                branch = Some(a.long_value("initial-branch", v)?.to_string())
            }
            Tok::Pos(dir) if directory.is_none() => directory = Some(dir),
            other => return Err(unsupported("init", other)),
        }
    }
    let target = match directory {
        Some(dir) => cx.absolute(dir),
        None => cx.cwd.clone(),
    };
    fs::create_dir_all(&target)?;
    let target = target.canonicalize()?;
    let git_dir = if bare {
        target.clone()
    } else {
        target.join(".git")
    };
    let shown = format!("{}/", git_dir.display());
    if is_git_dir(&git_dir) {
        if !quiet {
            cx.out(&format!(
                "Reinitialized existing Git repository in {shown}\n"
            ));
        }
        return Ok(());
    }
    let branch = match branch.or_else(|| default_branch(cx)) {
        Some(name) if !is_valid_branch_name(&name) => {
            return Err(Fail::fatal(format!(
                "invalid initial branch name: '{name}'"
            )))
        }
        Some(name) => name,
        None => "master".to_string(),
    };
    create(&git_dir, bare, &branch)?;
    if !quiet {
        cx.out(&format!("Initialized empty Git repository in {shown}\n"));
    }
    Ok(())
}

fn default_branch(cx: &Cx) -> Option<String> {
    cx.globals
        .config
        .iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case("init.defaultbranch"))
        .map(|(_, v)| v.clone())
}

fn create(git_dir: &Path, bare: bool, branch: &str) -> R<()> {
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
    write_atomically(
        &git_dir.join("HEAD"),
        format!("ref: refs/heads/{branch}\n").as_bytes(),
    )?;
    write_atomically(&git_dir.join("description"), DESCRIPTION.as_bytes())?;
    write_atomically(&git_dir.join("info/exclude"), EXCLUDE.as_bytes())?;
    let mut config = String::from("[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n");
    config.push_str(&format!("\tbare = {bare}\n"));
    if !bare {
        config.push_str("\tlogallrefupdates = true\n");
    }
    write_atomically(&git_dir.join("config"), config.as_bytes())?;
    Ok(())
}
