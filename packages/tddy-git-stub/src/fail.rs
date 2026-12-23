//! How a command ends when it does not succeed: git's own errors (exit 128 `fatal:`, exit 1
//! `error:`, a silent non-zero exit) and the stub's refusal of anything outside its contract.

use std::fmt;

/// A command's failure.
#[derive(Debug)]
pub enum Fail {
    /// `fatal: <message>`, exit 128 — git's `die()`.
    Fatal(String),
    /// `error: <message>`, exit `code`.
    Error(i32, String),
    /// Exit `code` with `text` on stderr verbatim (multi-line git messages).
    Raw(i32, String),
    /// Exit `code`, nothing on stderr (`rev-parse --verify -q`, `symbolic-ref -q`, `cat-file -e`).
    Silent(i32),
    /// Exit 129 with `error: <message>` — a malformed use of a supported option.
    Usage(String),
    /// Outside the contract: exit [`crate::UNSUPPORTED_EXIT`] naming the argv and this reason.
    Refuse(String),
}

/// A command's result.
pub type R<T> = Result<T, Fail>;

impl Fail {
    pub fn fatal(message: impl Into<String>) -> Fail {
        Fail::Fatal(message.into())
    }

    pub fn refuse(reason: impl Into<String>) -> Fail {
        Fail::Refuse(reason.into())
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        Fail::Fatal(e.to_string())
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::Fatal(m) | Fail::Error(_, m) | Fail::Usage(m) | Fail::Refuse(m) => {
                write!(f, "{m}")
            }
            Fail::Raw(_, m) => write!(f, "{m}"),
            Fail::Silent(c) => write!(f, "exit {c}"),
        }
    }
}
