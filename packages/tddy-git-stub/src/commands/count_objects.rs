//! `git count-objects -v`: the loose-object census. The stub keeps no packs, so every
//! pack figure is zero (produced by hand; git's are for its own layout).

use std::fs;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::repo::Repo;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut verbose = false;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('v') | Tok::Long("verbose", None) => verbose = true,
            other => return Err(unsupported("count-objects", other)),
        }
    }
    if !verbose {
        return Err(Fail::refuse(
            "only `git count-objects -v` is in the contract",
        ));
    }
    let repo = Repo::discover(cx)?;
    let (mut count, mut size_kib) = (0u64, 0u64);
    let objects = repo.common_dir.join("objects");
    if let Ok(dirs) = fs::read_dir(&objects) {
        for dir in dirs.flatten() {
            let name = dir.file_name().to_string_lossy().into_owned();
            if name.len() != 2 || !name.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            if let Ok(files) = fs::read_dir(dir.path()) {
                for file in files.flatten() {
                    let fname = file.file_name().to_string_lossy().into_owned();
                    if fname.len() != 38 || !fname.chars().all(|c| c.is_ascii_hexdigit()) {
                        continue;
                    }
                    count += 1;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::MetadataExt;
                        if let Ok(meta) = file.metadata() {
                            size_kib += meta.blocks() * 512 / 1024;
                        }
                    }
                }
            }
        }
    }
    cx.out(&format!(
        "count: {count}\nsize: {size_kib}\nin-pack: 0\npacks: 0\nsize-pack: 0\nprune-packable: 0\ngarbage: 0\nsize-garbage: 0\n"
    ));
    Ok(())
}
