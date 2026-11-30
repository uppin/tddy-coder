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
    // A pty transport prefixes the remote side's lines with its own tag; `remote: ` is git's.
    let line = line
        .trim()
        .strip_prefix("remote: ")
        .unwrap_or(line.trim())
        .trim();
    let lower = line.to_lowercase();
    if lower.contains("open the following url to authenticate") {
        let url = line
            .split_once(':')
            .and_then(|(_, after)| {
                after
                    .split_whitespace()
                    .find(|token| token.starts_with("http://") || token.starts_with("https://"))
            })
            .map(a_url);
        return Some(AuthPrompt {
            kind: AuthPromptKind::CoderExternalAuth,
            url,
        });
    }
    if lower.contains("saml sso") {
        return Some(AuthPrompt {
            kind: AuthPromptKind::GithubSamlSso,
            url: None,
        });
    }
    // A later line of the same refusal names the page to authorize on, without the words.
    if let Some(url) = line
        .split_whitespace()
        .find(|token| {
            token.starts_with("https://")
                && (token.contains("/sso?authorization_request=") || token.ends_with("/sso"))
        })
        .map(a_url)
    {
        return Some(AuthPrompt {
            kind: AuthPromptKind::GithubSamlSso,
            url: Some(url),
        });
    }
    if lower.contains("could not read username") || lower.contains("terminal prompts disabled") {
        return Some(AuthPrompt {
            kind: AuthPromptKind::GitCredentialPrompt,
            url: None,
        });
    }
    if lower.contains("permission denied (publickey") {
        return Some(AuthPrompt {
            kind: AuthPromptKind::SshPublickeyDenied,
            url: None,
        });
    }
    None
}

/// The url a prompt names: credentials scrubbed, and the punctuation a sentence's end may have
/// left on it taken off.
fn a_url(url: &str) -> String {
    let scrubbed = crate::scrub_credentials(url);
    scrubbed
        .trim_end_matches(['.', ',', '\'', '"', ')'])
        .to_string()
}

/// Watches a command's stderr for a credential prompt while a transport runs it: every line is
/// passed on to the transport's own observer first, and the first line that [`classify_auth_prompt`]
/// recognises is kept for [`race_auth_prompt`].
pub(crate) struct AuthWatch<'a> {
    also: &'a dyn crate::ExecObserver,
    hit: std::sync::Mutex<Option<AuthPrompt>>,
    found: tokio::sync::Notify,
}

impl<'a> AuthWatch<'a> {
    pub(crate) fn new(also: &'a dyn crate::ExecObserver) -> Self {
        Self {
            also,
            hit: std::sync::Mutex::new(None),
            found: tokio::sync::Notify::new(),
        }
    }

    /// The prompt seen so far, if any, taking it out.
    fn take(&self) -> Option<AuthPrompt> {
        self.hit.lock().expect("the auth watch's lock").take()
    }
}

impl crate::ExecObserver for AuthWatch<'_> {
    fn stderr_line(&self, line: &str) {
        self.also.stderr_line(line);
        let mut hit = self.hit.lock().expect("the auth watch's lock");
        if hit.is_none() {
            if let Some(prompt) = classify_auth_prompt(line) {
                *hit = Some(prompt);
                drop(hit);
                self.found.notify_one();
            }
        }
    }
}

/// Runs `run` — a transport's own command runner — under `watch` on `address`. The first
/// credential prompt `watch` sees stops `run`: dropping it is what stops the command on the target
/// (the transport's process-group guard, or its child's `kill_on_drop`), and the call fails
/// [`crate::RemoteShellError::NeedsAuthentication`]. A command that ends by itself after a prompt
/// was seen (git refusing to prompt, exit 128) fails the same way.
pub(crate) async fn race_auth_prompt<F>(
    address: crate::ShellAddress,
    watch: &AuthWatch<'_>,
    run: F,
) -> Result<crate::ExecOutput, crate::RemoteShellError>
where
    F: std::future::Future<Output = Result<crate::ExecOutput, crate::RemoteShellError>>,
{
    tokio::pin!(run);
    tokio::select! {
        biased;
        () = watch.found.notified() => {}
        result = &mut run => {
            return match watch.take() {
                Some(prompt) => Err(needs_authentication(address, prompt)),
                None => result,
            };
        }
    }
    // A prompt was seen. Returning ends this function, dropping the runner — which is what stops
    // the command on the target (the transport's process-group guard, or its child's
    // `kill_on_drop`) — before the caller sees the failure.
    let prompt = watch.take().expect("notified only once a prompt was seen");
    Err(needs_authentication(address, prompt))
}

fn needs_authentication(
    address: crate::ShellAddress,
    prompt: AuthPrompt,
) -> crate::RemoteShellError {
    crate::RemoteShellError::NeedsAuthentication {
        address,
        kind: prompt.kind,
        url: prompt.url,
    }
}
