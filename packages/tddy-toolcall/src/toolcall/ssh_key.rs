//! `ssh-key`: an agent's git asking its session's host to make the SSH key for a destination
//! usable — the operator is asked for a locked key's passphrase on the host, and the key is loaded
//! into the OS user's agent there (`#key-unlock` 4/7).
//!
//! Nothing secret crosses this socket in either direction. The request names where ssh is going;
//! the response says only whether ssh may now run. The passphrase is answered in the operator's
//! browser, decrypted on the host, and handed to `ssh-add` on its stdin — never to the agent.

use std::path::Path;

pub use crate::api::ssh_key::{SshKeyHandler, SshKeyRequest, SshKeyResponse};

/// Ask the session host listening on `socket` to make the key for `request` usable, and wait for
/// its answer — as long as the operator takes, up to the host's mid-session wait.
///
/// With no socket there is no host to ask: [`SshKeyResponse::Refused`], saying so.
pub async fn request_ssh_key(socket: Option<&Path>, request: &SshKeyRequest) -> SshKeyResponse {
    use super::dispatch_toolcall;

    let Some(socket) = socket else {
        return SshKeyResponse::Refused {
            reason: "TDDY_SOCKET is not set, so there is no session host to ask to unlock the \
                     SSH key; the agent's git over SSH only works in a managed session"
                .to_string(),
        };
    };
    let body = serde_json::json!({
        "type": "ssh-key",
        "host": request.host,
        "options": request.options,
    });
    match dispatch_toolcall(socket, body).await {
        Ok(response) => {
            if response.get("outcome").is_some() {
                return match serde_json::from_value(response) {
                    Ok(answer) => answer,
                    Err(e) => SshKeyResponse::Refused {
                        reason: format!(
                            "the session host sent an unrecognised answer to ssh-key: {e}"
                        ),
                    },
                };
            }
            match response["status"].as_str() {
                Some("error") => SshKeyResponse::Refused {
                    reason: response["message"]
                        .as_str()
                        .filter(|message| !message.is_empty())
                        .unwrap_or("the session host refused to unlock the SSH key")
                        .to_string(),
                },
                _ => SshKeyResponse::Refused {
                    reason: "the session host sent an unrecognised answer to ssh-key".to_string(),
                },
            }
        }
        Err(e) => SshKeyResponse::Refused {
            reason: format!("could not ask the session host to unlock the SSH key: {e}"),
        },
    }
}
