//! Turning what a host probe found into what `host.HostService` puts on the wire.
//!
//! Every mapper here keeps "we could not find out" apart from "there is nothing" — an empty string
//! for a git identity, an empty key list for an agent and a `false` for a desktop each mean two
//! different things to the operator reading them, and collapsing the pair is how a probe failure
//! comes to read as a finding.

use tddy_service_interface::proto::host::DesktopChannelKind;
use tddy_service_interface::proto::host::HostRemoteDesktop;

use crate::remote_desktop_probe::{DesktopChannel, DesktopProtocol, DesktopReachability};
use tddy_service_interface::proto::host::ProbeOutcome as ProtoProbeOutcome;

use tddy_service_interface::proto::host::HostGithubCli;

use crate::ssh_agent_add::AgentAddFailure;

use tddy_service_interface::proto::host::AddHostKeyOutcome;

use tddy_service_interface::proto::host::AddHostKeyResponse;

use crate::ssh_agent_add::SshAgentKeyAdder;

use crate::host_keypair::HostKeypair;

use crate::host_prompts::AnswerRejection;

use tddy_service_interface::proto::host::SshAgentKey;

use tddy_service_interface::proto::host::HostSshAgent;

use tddy_service_interface::proto::host::HostGitIdentity;

/// Map a probe outcome to its wire enum, keeping "could not run" apart from any finding.
fn proto_probe_outcome(outcome: &crate::host_tooling::ProbeOutcome) -> ProtoProbeOutcome {
    match outcome {
        crate::host_tooling::ProbeOutcome::Ok => ProtoProbeOutcome::Ok,
        crate::host_tooling::ProbeOutcome::Failed(_) => ProtoProbeOutcome::Failed,
        crate::host_tooling::ProbeOutcome::Unsupported => ProtoProbeOutcome::Unsupported,
    }
}

/// The operator-facing reason a probe failed, empty for every other outcome.
fn probe_failure_reason(outcome: &crate::host_tooling::ProbeOutcome) -> String {
    match outcome {
        crate::host_tooling::ProbeOutcome::Failed(reason) => reason.clone(),
        _ => String::new(),
    }
}

/// Put a probed git identity on the wire.
///
/// `configured` carries whether an identity was found at all, so a host with none is distinguishable
/// from one whose probe failed — both would otherwise arrive as two empty strings, and an operator
/// reading a blank name cannot tell which of the two to go and fix.
pub(crate) fn git_identity_message(git: &crate::host_tooling::GitIdentity) -> HostGitIdentity {
    let (user_name, user_email) = git.name_and_email.clone().unwrap_or_default();
    HostGitIdentity {
        outcome: proto_probe_outcome(&git.outcome) as i32,
        configured: git.name_and_email.is_some(),
        user_name,
        user_email,
        failure_reason: probe_failure_reason(&git.outcome),
    }
}

/// Put a probed ssh-agent state on the wire.
///
/// `reachable` carries whether an agent answered at all, so "an agent holding nothing" and "no agent
/// at all" stay apart: both arrive with an empty key list, and they send an operator to two
/// different places — one to load a key, the other to start an agent.
///
/// No key carries a path. The agent knows a comment, which is free text, and does not know which
/// file an identity came from.
pub(crate) fn ssh_agent_message(agent: &crate::ssh_agent::AgentStatus) -> HostSshAgent {
    HostSshAgent {
        outcome: proto_probe_outcome(&agent.outcome) as i32,
        reachable: agent.reachable,
        keys: agent
            .keys
            .iter()
            .map(|key| SshAgentKey {
                key_type: key.key_type.clone(),
                fingerprint: key.fingerprint.clone(),
                comment: key.comment.clone(),
            })
            .collect(),
        failure_reason: probe_failure_reason(&agent.outcome),
    }
}

/// Why an answer was refused, in words for the operator who sent it.
///
/// The three cases read very differently to whoever is at the dialog: one says try again, one says
/// start over, and one says someone else already answered this.
///
/// "No prompt is waiting on that answer" also covers a prompt raised by a **different** operator,
/// deliberately: the two must be indistinguishable, or the endpoint tells any authenticated caller
/// which prompt ids are live. See [`HostPromptRegistry::answer`].
pub(crate) fn rejection_reason(rejection: &AnswerRejection) -> String {
    match rejection {
        AnswerRejection::UnknownPrompt => "no prompt is waiting on that answer".to_string(),
        AnswerRejection::Expired => "this prompt expired before the answer arrived".to_string(),
        AnswerRejection::AlreadyAnswered => "this prompt has already been answered".to_string(),
    }
}

/// The one thing an operator is told when their answer did not open the key.
///
/// A single constant used by **both** failing arms of [`unlock_and_add`] — the answer this host
/// could not decrypt and the passphrase that did not unlock the key — because the two must be
/// indistinguishable to the caller, and two separately written strings are two strings that drift.
const ANSWER_DID_NOT_UNLOCK: &str = "that passphrase did not unlock this key";

/// Decrypt an answer, unlock the key at `subject` with it, and hand the identity to `os_user`'s
/// agent — then drop the passphrase.
///
/// Blocking, and deliberately one function: the plaintext exists as a local of this call and of no
/// other, is never returned, never stored and never logged. The browser encrypting the answer is
/// undone by a single `debug!` here, so nothing on this path formats anything derived from it.
pub(crate) fn unlock_and_add(
    keypair: &dyn HostKeypair,
    adder: &dyn SshAgentKeyAdder,
    files: &dyn crate::host_private_key::HostUserFiles,
    os_user: &str,
    subject: &str,
    encrypted_answer: &[u8],
) -> AddHostKeyResponse {
    // As `os_user`, and only from inside `os_user`'s home: `subject` is free text from a browser,
    // and this daemon can reach files its caller cannot. See [`crate::host_private_key`].
    let locked = match crate::host_private_key::read_private_key(files, os_user, subject) {
        Ok(key) => key,
        Err(reason) => return add_key_failed(AddHostKeyOutcome::KeyUnreadable, reason),
    };
    let passphrase = match keypair.decrypt(encrypted_answer) {
        Ok(plaintext) => plaintext,
        // Answered with the **same** refusal as a passphrase that did not unlock the key, and
        // deliberately: a response that told the two apart would hand any authenticated session one
        // clean bit per chosen ciphertext against this host's long-lived RSA key — the input a
        // Manger-style attack on RSA-OAEP runs on, and `AddHostKey` → `AnswerHostPrompt` is a loop
        // anyone with a session can drive. `decrypt_blinded` closes the timing channel; only an
        // indistinguishable *answer* closes this one.
        //
        // What actually happened goes to the log instead, where the operator debugging their own
        // host can read it and a caller probing the endpoint cannot. The reason describes the
        // failure of the decrypt, never its input: no plaintext was recovered to leak.
        Err(reason) => {
            log::debug!(
                target: "tddy_daemon::connection_service",
                "AddHostKey: this host could not decrypt the answer to its own prompt, which is \
                 reported to the caller as a passphrase that did not unlock the key: {reason}"
            );
            return add_key_failed(
                AddHostKeyOutcome::WrongPassphrase,
                ANSWER_DID_NOT_UNLOCK.to_string(),
            );
        }
    };
    unlock_with_passphrase(adder, os_user, locked, &passphrase)
}

/// Unlock the key at `subject` with a passphrase typed on this machine — taken by the operator
/// prompt store in plaintext over the local link (`#vault-prompt` 2/5) — and hand the identity to
/// `os_user`'s agent.
///
/// No decrypt: the answer arrives as the passphrase itself, so there is no ciphertext whose
/// failure could be told apart from a wrong passphrase.
pub(crate) fn unlock_with_plaintext_and_add(
    adder: &dyn SshAgentKeyAdder,
    files: &dyn crate::host_private_key::HostUserFiles,
    os_user: &str,
    subject: &str,
    plaintext: &[u8],
) -> AddHostKeyResponse {
    // As `os_user`, and only from inside `os_user`'s home — the same confinement as
    // [`unlock_and_add`], whose read this mirrors.
    let locked = match crate::host_private_key::read_private_key(files, os_user, subject) {
        Ok(key) => key,
        Err(reason) => return add_key_failed(AddHostKeyOutcome::KeyUnreadable, reason),
    };
    unlock_with_passphrase(adder, os_user, locked, plaintext)
}

/// Unlock `locked` with `passphrase` and hand the identity to `os_user`'s agent — the tail
/// [`unlock_and_add`] and [`unlock_with_plaintext_and_add`] share, so an unlock that works one
/// way works the other.
fn unlock_with_passphrase(
    adder: &dyn SshAgentKeyAdder,
    os_user: &str,
    locked: ssh_key::PrivateKey,
    passphrase: &[u8],
) -> AddHostKeyResponse {
    let unlocked = if locked.is_encrypted() {
        match locked.decrypt(passphrase) {
            Ok(key) => key,
            // Nothing from the failure is carried out: `ssh-key` says only that the unlock did not
            // work, and the one thing an operator can do about it is type it again.
            Err(_) => {
                return add_key_failed(
                    AddHostKeyOutcome::WrongPassphrase,
                    ANSWER_DID_NOT_UNLOCK.to_string(),
                )
            }
        }
    } else {
        // A key that needs no passphrase, answered anyway. Reporting a wrong passphrase would be
        // untrue — `PrivateKey::decrypt` refuses an already-decrypted key rather than checking one.
        locked
    };
    // The passphrase is borrowed: the owned bytes drop with the caller — the decrypted `Vec`
    // in [`unlock_and_add`], or the zeroed `Passphrase` the store handed over — once this returns.
    let fingerprint = unlocked.fingerprint(ssh_key::HashAlg::Sha256).to_string();
    match adder.add_identity(os_user, &unlocked) {
        Ok(()) => AddHostKeyResponse {
            added: true,
            outcome: AddHostKeyOutcome::Added as i32,
            fingerprint,
            failure_reason: String::new(),
        },
        Err(AgentAddFailure::Unreachable) => add_key_failed(
            AddHostKeyOutcome::NoAgent,
            format!("no ssh-agent is reachable for {os_user} on this host"),
        ),
        // An agent answered and said no, which is neither of the named failures: the key was read
        // and unlocked, and an agent is running. What it said is passed on for the operator to
        // report — it describes the exchange, never the key.
        Err(AgentAddFailure::Refused(reason)) => add_key_failed(
            AddHostKeyOutcome::Unspecified,
            format!("{os_user}'s ssh-agent refused the key: {reason}"),
        ),
    }
}

/// An add that put no key in the agent, saying which failure it was and why.
///
/// The reason is for an operator to read. It never quotes the answer, in any form — the response
/// message says so, and every caller here builds it from what the *host* did, never from what
/// arrived.
pub(crate) fn add_key_failed(outcome: AddHostKeyOutcome, reason: String) -> AddHostKeyResponse {
    AddHostKeyResponse {
        added: false,
        outcome: outcome as i32,
        fingerprint: String::new(),
        failure_reason: reason,
    }
}

/// Put a probed `gh` state on the wire. The login is the **host's**, not the calling session's.
pub(crate) fn github_cli_message(gh: &crate::host_tooling::GithubCliStatus) -> HostGithubCli {
    HostGithubCli {
        outcome: proto_probe_outcome(&gh.outcome) as i32,
        installed: gh.installed,
        authenticated: gh.authenticated,
        login: gh.login.clone().unwrap_or_default(),
        failure_reason: probe_failure_reason(&gh.outcome),
    }
}

/// Put a probed `coder` CLI state on the wire. No version is an empty string.
pub(crate) fn coder_cli_message(
    coder: &crate::host_tooling::CoderCliStatus,
) -> tddy_service_interface::proto::host::HostCoderCli {
    tddy_service_interface::proto::host::HostCoderCli {
        installed: coder.installed,
        version: coder.version.clone().unwrap_or_default(),
    }
}

/// Put one probed remote-desktop reading on the wire.
///
/// `can_bridge` and `desktop_reachable` are carried as two fields because they are two facts: "this
/// daemon has no bridge binary" and "nothing is serving a desktop here" have unrelated fixes, and a
/// single flag could not send an operator to the right one. `port` travels with them so an
/// unreachable reading is not read as authoritative for a host serving somewhere non-default.
pub(crate) fn host_remote_desktop_message(reading: &DesktopReachability) -> HostRemoteDesktop {
    HostRemoteDesktop {
        outcome: proto_probe_outcome(&reading.outcome) as i32,
        // `screen_sharing.proto`'s `Protocol` values, which `DesktopProtocol`'s discriminants
        // mirror rather than restate — two enums meaning the same thing drift apart.
        protocol: reading.protocol as i32,
        can_bridge: reading.can_bridge,
        desktop_reachable: reading.desktop_reachable,
        port: u32::from(reading.port),
        failure_reason: probe_failure_reason(&reading.outcome),
        channel_id: channel_id_of(reading),
        kind: channel_kind_of(reading.channel) as i32,
        display: match reading.channel {
            DesktopChannel::X11Display(display) => display,
            DesktopChannel::Endpoint => 0,
        },
        label: match reading.channel {
            DesktopChannel::X11Display(display) => format!("Display :{display}"),
            DesktopChannel::Endpoint => String::new(),
        },
        device_id: String::new(),
    }
}

/// The stable identity of a channel on its host: `x11:<display>` for a display, otherwise
/// `<protocol>:<port>` for the endpoint.
fn channel_id_of(reading: &DesktopReachability) -> String {
    match reading.channel {
        DesktopChannel::X11Display(display) => format!("x11:{display}"),
        DesktopChannel::Endpoint => {
            let protocol = match reading.protocol {
                DesktopProtocol::Vnc => "vnc",
                DesktopProtocol::Rdp => "rdp",
            };
            format!("{protocol}:{}", reading.port)
        }
    }
}

fn channel_kind_of(channel: DesktopChannel) -> DesktopChannelKind {
    match channel {
        DesktopChannel::Endpoint => DesktopChannelKind::Endpoint,
        DesktopChannel::X11Display(_) => DesktopChannelKind::X11Display,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_tooling::ProbeOutcome;
    use crate::remote_desktop_probe::{DesktopChannel, DesktopProtocol, DesktopReachability};
    use tddy_service_interface::proto::host::DesktopChannelKind;

    fn a_reading_for(channel: DesktopChannel, port: u16) -> DesktopReachability {
        DesktopReachability {
            outcome: ProbeOutcome::Ok,
            channel,
            protocol: DesktopProtocol::Vnc,
            can_bridge: true,
            desktop_reachable: true,
            port,
        }
    }

    #[test]
    fn names_an_x11_channel_by_its_display() {
        // Given
        let reading = a_reading_for(DesktopChannel::X11Display(1), 0);

        // When
        let message = host_remote_desktop_message(&reading);

        // Then
        assert_eq!(
            (
                message.kind,
                message.display,
                message.channel_id.as_str(),
                message.label.as_str()
            ),
            (
                DesktopChannelKind::X11Display as i32,
                1,
                "x11:1",
                "Display :1"
            )
        );
    }

    #[test]
    fn identifies_an_endpoint_channel_by_its_protocol_and_port() {
        // Given
        let reading = a_reading_for(DesktopChannel::Endpoint, 5900);

        // When
        let message = host_remote_desktop_message(&reading);

        // Then
        assert_eq!(
            (message.kind, message.channel_id.as_str()),
            (DesktopChannelKind::Endpoint as i32, "vnc:5900")
        );
    }
}
