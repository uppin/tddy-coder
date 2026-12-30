//! Brokered tmux output contract: exit code 1 is decoded properly (not SIGHUP) and stderr is
//! forwarded so `"no server running"` classifies cleanly.

use tddy_cli_sessions::tmux::output_from_brokered_run;
use tddy_spawn_api::api::user_processes::UserRunOutput;

#[test]
fn brokered_tmux_output_decodes_exit_code_one_and_forwards_no_server_stderr() {
    // Given a brokered `tmux list-sessions` run where no server is running
    let raw = UserRunOutput {
        status: 1,
        stdout: Vec::new(),
        stderr: b"no server running on /tmp/tmux-1000/default\n".to_vec(),
    };

    // When converted into a `std::process::Output`
    let output = output_from_brokered_run(raw);

    // Then the exit status reports exit code 1 (never killed by a signal) and stderr is preserved
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "no server running on /tmp/tmux-1000/default\n"
    );
}
