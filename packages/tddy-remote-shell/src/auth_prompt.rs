//! Telling a credential prompt nobody will answer from a command's ordinary output.
//!
//! A remote command run without a terminal anyone types into can still stop and wait for a
//! credential: Coder's `gitaskpass` prints where to authenticate and then blocks until someone does.
//! A request marked [`crate::ExecRequest::fail_on_auth_prompt`] has each stderr line it writes held
//! against [`classify_auth_prompt`]; the first line that matches stops the command on the target and
//! fails the call [`crate::RemoteShellError::NeedsAuthentication`], at once rather than at its
//! (hours-long) deadline.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-remote-call-needs-authentication.md

use std::fmt;

/// Which credential a command stopped to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthPromptKind {
    /// Coder's `gitaskpass`: *"Open the following URL to authenticate with Git: <url>"*. The url is
    /// the deployment's `/external-auth/<provider>` page.
    CoderExternalAuth,
    /// git itself, prompting refused: *"could not read Username for '<url>'"* or
    /// *"terminal prompts disabled"*.
    GitCredentialPrompt,
    /// GitHub refusing a token or key not authorized for an organization's SAML SSO. The url is
    /// the authorization page GitHub names, when it names one.
    GithubSamlSso,
    /// ssh refusing every key: *"Permission denied (publickey)"*.
    SshPublickeyDenied,
}

impl AuthPromptKind {
    /// The stable name an error kind or a record carries (`coder_external_auth`, …).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CoderExternalAuth => "coder_external_auth",
            Self::GitCredentialPrompt => "git_credential_prompt",
            Self::GithubSamlSso => "github_saml_sso",
            Self::SshPublickeyDenied => "ssh_publickey_denied",
        }
    }

    /// What the operator does so the next attempt gets its credential.
    #[must_use]
    pub fn advice(self) -> &'static str {
        match self {
            Self::CoderExternalAuth => {
                "open the URL and link the account in Coder's external auth, then start again"
            }
            Self::GitCredentialPrompt => {
                "give git a credential on the target (e.g. `gh auth setup-git`), then start again"
            }
            Self::GithubSamlSso => {
                "authorize the token or key for the organization's SAML SSO, then start again"
            }
            Self::SshPublickeyDenied => {
                "add an ssh key the git host accepts on the target, then start again"
            }
        }
    }
}

impl fmt::Display for AuthPromptKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A credential prompt recognised in one line of a command's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthPrompt {
    pub kind: AuthPromptKind,
    /// Where to authenticate, when the line names a place (Coder's external-auth page, GitHub's SSO
    /// page); credentials scrubbed.
    pub url: Option<String>,
}

/// The credential prompt `line` is, if it is one. `line` is one whole line without its ending, as
/// [`crate::ExecObserver::stderr_line`] is told it. Progress (`Receiving objects: 42%`), warnings and
/// any other line are `None`.
#[must_use]
pub fn classify_auth_prompt(line: &str) -> Option<AuthPrompt> {
    // FIXME(n20 green): recognise the four kinds (changeset step 1).
    let _ = line;
    None
}
