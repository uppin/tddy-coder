//! Argument scanning for one subcommand: short flags (clustered, with attached values), long flags
//! (`--name`, `--name=value`, `--name value`), `--`, and positionals. A command matches the tokens
//! against its own allow-list and refuses the rest — there is no catch-all that ignores a flag.

use std::fmt;

use crate::fail::{Fail, R};

#[derive(Clone, Copy, Debug)]
pub enum Tok<'a> {
    Short(char),
    Long(&'a str, Option<&'a str>),
    Pos(&'a str),
    /// A `--` was seen; everything after it is [`Tok::Pos`].
    DashDash,
}

impl fmt::Display for Tok<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Short(c) => write!(f, "-{c}"),
            Tok::Long(name, Some(v)) => write!(f, "--{name}={v}"),
            Tok::Long(name, None) => write!(f, "--{name}"),
            Tok::Pos(p) => write!(f, "{p}"),
            Tok::DashDash => write!(f, "--"),
        }
    }
}

pub struct Args<'a> {
    args: &'a [String],
    i: usize,
    /// The rest of a short-flag cluster: (the argument, offset of the next character).
    cluster: Option<(&'a str, usize)>,
    after_dashdash: bool,
}

impl<'a> Args<'a> {
    pub fn new(args: &'a [String]) -> Args<'a> {
        Args {
            args,
            i: 0,
            cluster: None,
            after_dashdash: false,
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<Tok<'a>> {
        if let Some((arg, at)) = self.cluster {
            let c = arg[at..].chars().next()?;
            let next = at + c.len_utf8();
            self.cluster = (next < arg.len()).then_some((arg, next));
            return Some(Tok::Short(c));
        }
        let arg = self.args.get(self.i)?.as_str();
        self.i += 1;
        if self.after_dashdash || arg == "-" || !arg.starts_with('-') {
            return Some(Tok::Pos(arg));
        }
        if arg == "--" {
            self.after_dashdash = true;
            return Some(Tok::DashDash);
        }
        if let Some(long) = arg.strip_prefix("--") {
            return Some(match long.split_once('=') {
                Some((name, value)) => Tok::Long(name, Some(value)),
                None => Tok::Long(long, None),
            });
        }
        let c = arg[1..].chars().next()?;
        let next = 1 + c.len_utf8();
        self.cluster = (next < arg.len()).then_some((arg, next));
        Some(Tok::Short(c))
    }

    /// The value of the short flag just returned: the rest of its cluster, else the next argument.
    pub fn short_value(&mut self, flag: char) -> R<&'a str> {
        if let Some((arg, at)) = self.cluster.take() {
            return Ok(&arg[at..]);
        }
        self.next_arg()
            .ok_or_else(|| Fail::Usage(format!("switch `{flag}' requires a value")))
    }

    /// The value of the long flag just returned: its `=value`, else the next argument.
    pub fn long_value(&mut self, name: &str, inline: Option<&'a str>) -> R<&'a str> {
        match inline {
            Some(v) => Ok(v),
            None => self
                .next_arg()
                .ok_or_else(|| Fail::Usage(format!("option `{name}' requires a value"))),
        }
    }

    fn next_arg(&mut self) -> Option<&'a str> {
        let arg = self.args.get(self.i)?;
        self.i += 1;
        Some(arg.as_str())
    }

    /// What is left of the current short cluster, consumed (`-12` after `1`).
    pub fn cluster_rest(&mut self) -> Option<&'a str> {
        self.cluster.take().map(|(arg, at)| &arg[at..])
    }

    /// Every remaining argument, unscanned.
    pub fn rest(&mut self) -> Vec<&'a str> {
        let rest = self.args[self.i..].iter().map(String::as_str).collect();
        self.i = self.args.len();
        rest
    }
}

/// The refusal for a flag outside the contract.
pub fn unsupported(command: &str, tok: Tok<'_>) -> Fail {
    Fail::refuse(format!("`{tok}` of `git {command}` is not in the contract"))
}
