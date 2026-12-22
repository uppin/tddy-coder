//! What a command sees of its invocation: where it runs, its environment and its output streams.

use std::path::{Path, PathBuf};

use crate::fail::{Fail, R};
use crate::{Context, GlobalOptions};

/// One invocation, after `-C` has been applied.
pub struct Cx<'a> {
    pub ctx: &'a Context,
    pub globals: &'a GlobalOptions,
    /// The working directory, canonical.
    pub cwd: PathBuf,
}

impl<'a> Cx<'a> {
    pub fn new(ctx: &'a Context, globals: &'a GlobalOptions) -> R<Cx<'a>> {
        let mut cwd = ctx.cwd.clone();
        for dir in &globals.dirs {
            let next = if Path::new(dir).is_absolute() {
                PathBuf::from(dir)
            } else {
                cwd.join(dir)
            };
            if !next.is_dir() {
                return Err(Fail::fatal(format!(
                    "cannot change to '{dir}': No such file or directory"
                )));
            }
            cwd = next;
        }
        let cwd = cwd.canonicalize().unwrap_or(cwd);
        Ok(Cx { ctx, globals, cwd })
    }

    pub fn out(&self, text: &str) {
        (self.ctx.stdout)(text.as_bytes());
    }

    pub fn out_bytes(&self, bytes: &[u8]) {
        (self.ctx.stdout)(bytes);
    }

    pub fn err(&self, text: &str) {
        (self.ctx.stderr)(text.as_bytes());
    }

    pub fn env(&self, name: &str) -> Option<&str> {
        self.ctx
            .env
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Everything on standard input, read when first asked for.
    pub fn stdin(&self) -> Vec<u8> {
        (self.ctx.stdin)()
    }

    /// `path` made absolute against the working directory (no symlink resolution).
    pub fn absolute(&self, path: &str) -> PathBuf {
        let path = Path::new(path);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.cwd.join(path)
        }
    }
}
