//! Author and committer identity, resolved the way git does from the environment and the
//! repository config. Unlike git the stub never guesses a name from the host's user database: a
//! missing identity is git's own "Author identity unknown" failure.

use crate::config::Config;
use crate::cx::Cx;
use crate::date::{self, When};
use crate::fail::{Fail, R};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub when: When,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Author,
    Committer,
}

impl Signature {
    /// `Name <email> 1700000000 +0000`, as stored in a commit.
    pub fn render(&self) -> String {
        format!("{} <{}> {}", self.name, self.email, self.when.raw())
    }

    pub fn parse(line: &str) -> Option<Signature> {
        let open = line.find(" <")?;
        let close = line.rfind("> ")?;
        let (unix, tz) = line[close + 2..].split_once(' ')?;
        Some(Signature {
            name: line[..open].to_string(),
            email: line[open + 2..close].to_string(),
            when: When {
                unix: unix.parse().ok()?,
                tz: tz.to_string(),
            },
        })
    }
}

/// git strips these from both ends of a name or an email.
fn without_crud(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ' || ".,:;<>\"\\'".contains(c))
}

fn role_keys(role: Role) -> (&'static str, &'static str, &'static str, &'static str) {
    match role {
        Role::Author => (
            "GIT_AUTHOR_NAME",
            "GIT_AUTHOR_EMAIL",
            "GIT_AUTHOR_DATE",
            "author",
        ),
        Role::Committer => (
            "GIT_COMMITTER_NAME",
            "GIT_COMMITTER_EMAIL",
            "GIT_COMMITTER_DATE",
            "committer",
        ),
    }
}

/// The identity for `role`, with its date from the environment (or now).
pub fn signature(cx: &Cx, config: &Config, role: Role) -> R<Signature> {
    let (name_env, email_env, date_env, section) = role_keys(role);
    let name = cx
        .env(name_env)
        .map(str::to_string)
        .or_else(|| config.string(&format!("{section}.name")))
        .or_else(|| config.string("user.name"));
    let email = cx
        .env(email_env)
        .map(str::to_string)
        .or_else(|| config.string(&format!("{section}.email")))
        .or_else(|| config.string("user.email"))
        .or_else(|| cx.env("EMAIL").map(str::to_string));
    let (Some(name), Some(email)) = (name, email) else {
        return Err(identity_unknown());
    };
    let (name, email) = (
        without_crud(&name).to_string(),
        without_crud(&email).to_string(),
    );
    if name.is_empty() {
        return Err(Fail::fatal(format!(
            "empty ident name (for <{email}>) not allowed"
        )));
    }
    let when = match cx.env(date_env) {
        Some(text) => {
            date::parse(text).ok_or_else(|| Fail::fatal(format!("invalid date format: {text}")))?
        }
        None => When::now(),
    };
    Ok(Signature { name, email, when })
}

fn identity_unknown() -> Fail {
    Fail::Raw(
        128,
        "Author identity unknown\n\n*** Please tell me who you are.\n\nRun\n\n  git config --global user.email \"you@example.com\"\n  git config --global user.name \"Your Name\"\n\nto set your account's default identity.\nOmit --global to set the identity only in this repository.\n\nfatal: unable to auto-detect email address (got 'unknown@localhost.(none)')\n".to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_round_trips_through_its_commit_line() {
        // Given
        let line = "Ada Lovelace <ada@example.com> 1700000000 +0100";
        // When
        let parsed = Signature::parse(line).unwrap();
        // Then
        assert_eq!(parsed.name, "Ada Lovelace");
        assert_eq!(parsed.email, "ada@example.com");
        assert_eq!(parsed.render(), line);
    }

    #[test]
    fn crud_is_stripped_from_both_ends() {
        // Given / When / Then
        assert_eq!(without_crud(" <ada@x.org>. "), "ada@x.org");
    }
}
