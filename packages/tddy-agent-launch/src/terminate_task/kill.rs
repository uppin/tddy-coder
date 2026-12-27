//! Signalling a session's processes: the pid and the tmux session holding its agent.

/// `kill(pid, signal)`, ignoring whether it landed: the wait loop reads whether the target is
/// still running, which is the only answer that matters.
pub(super) fn signal_pid(pid: u32, signal: libc::c_int) {
    unsafe {
        libc::kill(pid as libc::pid_t, signal);
    }
}

/// Kill `os_user`'s tmux session `name` off the async runtime: `tmux kill-session` blocks, and a
/// kill that fails is logged — the pane SIGTERM below still runs, so a session the kill missed
/// is still ended.
pub(super) async fn kill_tmux_session_blocking(os_user: &str, name: &str) {
    let (user, session) = (os_user.to_string(), name.to_string());
    let (kill_user, kill_session) = (user.clone(), session.clone());
    match tokio::task::spawn_blocking(move || {
        tddy_cli_sessions::tmux::kill_tmux_session(&kill_user, &kill_session)
    })
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::warn!(
            target: "tddy_daemon::terminate_session",
            "could not kill tmux session {session:?} of {user}: {error}"
        ),
        Err(error) => log::warn!(
            target: "tddy_daemon::terminate_session",
            "the kill of tmux session {session:?} of {user} did not finish: {error}"
        ),
    }
}
