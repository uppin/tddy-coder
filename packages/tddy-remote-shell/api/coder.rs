//! What the `coder` CLI needs to reach a deployment and one of its workspaces.

use std::fmt;

use tddy_credentials_api::api::SecretString;

/// What the `coder` CLI needs to reach a deployment: where it is, and the session token to
/// present there.
///
/// Held in memory for the life of the shell that owns it. `Debug` shows the URL and never the
/// token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoderCredentials {
    /// The deployment's root, e.g. `https://coder.example.com`, as the CLI takes it in `CODER_URL`.
    pub url: String,
    /// The session token, as the CLI takes it in `CODER_SESSION_TOKEN`.
    pub token: SecretString,
}

impl CoderCredentials {
    pub fn new(url: impl Into<String>, token: SecretString) -> Self {
        Self {
            url: url.into(),
            token,
        }
    }
}

/// One workspace of a deployment, and optionally one of its agents.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CoderWorkspaceRef {
    /// The login name of the user the workspace belongs to.
    pub owner: String,
    /// The workspace's name, unique among its owner's.
    pub name: String,
    /// The agent to reach, for a workspace with more than one; `None` leaves the choice to the
    /// CLI, which is right for a workspace with exactly one.
    pub agent: Option<String>,
}

impl CoderWorkspaceRef {
    /// `owner`'s workspace `name`, on whichever agent it has.
    pub fn new(owner: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            owner: owner.into(),
            name: name.into(),
            agent: None,
        }
    }

    /// This workspace, on its agent `agent`.
    pub fn on_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = Some(agent.into());
        self
    }
}

/// The workspace as `coder ssh` is given it: `<owner>/<name>`, then `.<agent>` when one is named.
impl fmt::Display for CoderWorkspaceRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)?;
        if let Some(agent) = &self.agent {
            write!(f, ".{agent}")?;
        }
        Ok(())
    }
}
