//! The workspaces a Coder account can reach, behind `ListCoderWorkspaces`.
//!
//! The values and the two ports are the interface's
//! (`tddy_host_service_api::api::coder_workspaces`). What stays here is what a service that was
//! given neither port answers with.

use async_trait::async_trait;

pub use tddy_host_service_api::api::coder_workspaces::{
    CoderCredentialError, CoderCredentialSource, CoderCredentials, CoderWorkspace,
    CoderWorkspaceListError, CoderWorkspaceSource,
};

/// What a service that was never given a vault or a deployment client answers with: every listing
/// fails, saying this daemon was not wired for Coder.
pub(crate) struct CoderNotWired;

const NOT_WIRED: &str = "this daemon was started without Coder accounts";

impl CoderCredentialSource for CoderNotWired {
    fn credentials_for(
        &self,
        _subject: &str,
        _account_id: &str,
    ) -> Result<CoderCredentials, CoderCredentialError> {
        Err(CoderCredentialError::Unavailable(NOT_WIRED.to_string()))
    }
}

#[async_trait]
impl CoderWorkspaceSource for CoderNotWired {
    async fn workspaces(
        &self,
        _credentials: &CoderCredentials,
    ) -> Result<Vec<CoderWorkspace>, CoderWorkspaceListError> {
        Err(CoderWorkspaceListError::Unusable(NOT_WIRED.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn a_service_that_was_never_wired_for_coder_says_so() {
        // Given / When
        let refused = CoderNotWired.credentials_for("ada", "coder-u1@coder.example.com");

        // Then
        assert_eq!(
            refused,
            Err(CoderCredentialError::Unavailable(
                "this daemon was started without Coder accounts".to_string()
            ))
        );
    }
}
