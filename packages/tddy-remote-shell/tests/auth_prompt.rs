//! Which lines of a remote command's output are a credential prompt nobody will answer.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-remote-call-needs-authentication.md

use pretty_assertions::assert_eq;
use tddy_remote_shell::{classify_auth_prompt, AuthPrompt, AuthPromptKind};

fn a_prompt(kind: AuthPromptKind, url: Option<&str>) -> Option<AuthPrompt> {
    Some(AuthPrompt {
        kind,
        url: url.map(str::to_string),
    })
}

#[test]
fn coders_external_auth_prompt_is_recognised_with_its_url() {
    // Given the line `coder gitaskpass` prints before it blocks
    let line = "Open the following URL to authenticate with Git: https://coder.ireland-devex.example.net/external-auth/github";

    // When / Then
    assert_eq!(
        classify_auth_prompt(line),
        a_prompt(
            AuthPromptKind::CoderExternalAuth,
            Some("https://coder.ireland-devex.example.net/external-auth/github")
        )
    );
}

#[test]
fn git_refusing_to_prompt_for_a_username_is_recognised() {
    // Given git's two words for a credential it may not ask for
    let lines = [
        "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
        "fatal: could not read Username for 'https://github.com': No such device or address",
        "error: terminal prompts disabled",
    ];

    // When
    let kinds: Vec<_> = lines
        .iter()
        .map(|line| classify_auth_prompt(line).map(|prompt| prompt.kind))
        .collect();

    // Then
    assert_eq!(kinds, vec![Some(AuthPromptKind::GitCredentialPrompt); 3]);
}

#[test]
fn github_saml_sso_is_recognised_with_the_authorization_url_it_names() {
    // Given GitHub refusing a token not authorized for an organization's SSO
    let refused = "remote: The 'acme' organization has enabled or enforced SAML SSO. To access";
    let named = "remote: https://github.com/orgs/acme/sso?authorization_request=AbC123";

    // When / Then: the first line is the prompt; a later line naming the page is one too
    assert_eq!(
        (classify_auth_prompt(refused), classify_auth_prompt(named)),
        (
            a_prompt(AuthPromptKind::GithubSamlSso, None),
            a_prompt(
                AuthPromptKind::GithubSamlSso,
                Some("https://github.com/orgs/acme/sso?authorization_request=AbC123")
            ),
        )
    );
}

#[test]
fn ssh_refusing_every_key_is_recognised() {
    // Given
    let line = "git@github.com: Permission denied (publickey).";

    // When / Then
    assert_eq!(
        classify_auth_prompt(line),
        a_prompt(AuthPromptKind::SshPublickeyDenied, None)
    );
}

#[test]
fn progress_and_ordinary_errors_are_no_prompt() {
    // Given what a working clone prints, and failures that are not about a credential
    let lines = [
        "Cloning into '/home/coder/.tddy/repos/widgets'...",
        "remote: Enumerating objects: 4211, done.",
        "Receiving objects:  42% (1769/4211), 12.40 MiB | 6.20 MiB/s",
        "Resolving deltas: 100% (2871/2871), done.",
        "fatal: repository 'https://github.com/acme/nope.git/' not found",
        "warning: redirecting to https://github.com/acme/widgets.git/",
        "",
    ];

    // When
    let prompts: Vec<_> = lines
        .iter()
        .filter_map(|l| classify_auth_prompt(l))
        .collect();

    // Then
    assert_eq!(prompts, vec![]);
}

#[test]
fn a_url_carrying_a_credential_is_scrubbed() {
    // Given a prompt whose url carries a token
    let line = "Open the following URL to authenticate with Git: https://user:s3cr3t-token@coder.example.com/external-auth/github";

    // When
    let url = classify_auth_prompt(line).and_then(|prompt| prompt.url);

    // Then
    let url = url.expect("the prompt names its url");
    assert!(!url.contains("s3cr3t-token"), "{url}");
    assert!(
        url.ends_with("coder.example.com/external-auth/github"),
        "{url}"
    );
}
