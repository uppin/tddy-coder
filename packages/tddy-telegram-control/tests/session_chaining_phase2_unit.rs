//! Granular Phase 2 session-chaining tests (GREEN).

#[test]
fn phase2_live_tcp_dispatch_ready_is_false_until_green() {
    // When / Then
    tddy_telegram_control::telegram_bot::chain_phase2_tcp_dispatch_marker_probe();
    assert!(
        tddy_telegram_control::telegram_bot::session_chaining_phase2_live_tcp_dispatch_ready(),
        "GREEN: live tcp: dispatch enabled for chain parent callbacks"
    );
}

#[test]
fn phase2_chain_base_merge_ready_is_false_until_green() {
    // When / Then
    assert!(
        tddy_telegram_control::telegram_session_control::session_chaining_phase2_chain_base_merge_ready(),
        "GREEN: chain base merge wired for Telegram spawn"
    );
}
