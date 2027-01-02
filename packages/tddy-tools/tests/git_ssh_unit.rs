//! `tddy-tools git-ssh`'s own rules: where git's ssh is going, and what the session host may say
//! back (`#key-unlock` 4/7).
//!
//! The wrapper as git runs it is `tddy-tools-cli/tests/git_ssh_cli.rs`; the session host's answer
//! is `tddy-agent-launch/whole/wiring-tests/tests/agent_git_ssh_acceptance.rs`.

use pretty_assertions::assert_eq;
use tddy_ssh_key_api::api::SshDestination;
use tddy_toolcall_api::api::ssh_key::SshKeyResponse;
use tddy_tools::git_ssh::parse_ssh_destination;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn parses_host_port_and_user_from_git_ssh_arguments() {
    // Given what git passes its GIT_SSH_COMMAND for a push to a server on port 2222
    let git_passes = args(&[
        "-o",
        "SendEnv=GIT_PROTOCOL",
        "-p",
        "2222",
        "git@git.example.com",
        "git-receive-pack '/acme/alpha.git'",
    ]);

    // When the wrapper reads it
    let destination = parse_ssh_destination(&git_passes);

    // Then the destination is the host, with every option before it and the user as `-l`, and the
    // remote command is not part of it
    assert_eq!(
        destination,
        Ok(SshDestination::to("git.example.com").with_options([
            "-o",
            "SendEnv=GIT_PROTOCOL",
            "-p",
            "2222",
            "-l",
            "git",
        ]))
    );
}

#[test]
fn options_the_caller_put_in_git_ssh_command_stay_with_the_destination() {
    // Given a GIT_SSH_COMMAND naming its own config and key before git's arguments
    let git_passes = args(&[
        "-F",
        "/dev/null",
        "-i",
        "/home/ada/.ssh/deploy",
        "github.com",
        "git-upload-pack 'acme/alpha.git'",
    ]);

    // When the wrapper reads it
    let destination = parse_ssh_destination(&git_passes);

    // Then they are what the key check sees
    assert_eq!(
        destination,
        Ok(SshDestination::to("github.com").with_options([
            "-F",
            "/dev/null",
            "-i",
            "/home/ada/.ssh/deploy",
        ]))
    );
}

#[test]
fn arguments_naming_no_host_are_refused() {
    assert!(parse_ssh_destination(&args(&["-p", "22"])).is_err());
}

#[test]
fn the_ssh_key_response_has_no_field_that_could_carry_a_secret() {
    // Given every answer the session host can give
    let answers = [
        SshKeyResponse::ready(),
        SshKeyResponse::ready_with_agent("/run/user/1000/openssh_agent"),
        SshKeyResponse::Refused {
            reason: "the key is locked".to_string(),
        },
        SshKeyResponse::Expired,
        SshKeyResponse::Cancelled,
    ];

    // When each is put on the wire
    let mut fields: Vec<String> = answers
        .iter()
        .flat_map(|answer| {
            serde_json::to_value(answer)
                .expect("an answer serializes")
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect();
    fields.sort();
    fields.dedup();

    // Then the only fields are the outcome, an optional daemon-host agent socket path, and a refusal's reason
    assert_eq!(
        fields,
        vec![
            "agent_socket".to_string(),
            "outcome".to_string(),
            "reason".to_string(),
        ]
    );
}
