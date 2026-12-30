//! The daemon writes and renews a session's token file (`tddy-agent-launch`); the tool client reads
//! it (`tddy-session-tool-client`). The two name the same variable and renew at the same margin.

#[test]
fn the_daemon_and_the_tool_client_agree_on_the_token_file_variable_and_the_renewal_margin() {
    // Given the daemon side's and the tool client's constants
    let daemon_side = (
        tddy_agent_launch::agent_token_renewal::SESSION_TOKEN_FILE_ENV,
        tddy_agent_launch::agent_token_renewal::RENEWAL_MARGIN,
    );
    let client_side = (
        tddy_session_tool_client::session_token::SESSION_TOKEN_FILE_ENV,
        tddy_session_tool_client::session_token::RENEWAL_MARGIN,
    );

    // When they are compared
    // Then they are equal
    assert_eq!(daemon_side, client_side);
}
