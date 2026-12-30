//! Supervised probe contract: non-canonical SSH config listing, brokered missing-file stderr
//! propagation, and Unix wait-status exit-code + stderr handling for brokered host tooling probes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tddy_host_service::host_private_key::{format_brokered_capture_output, HostUserFiles};
use tddy_host_service::host_tooling::{exit_status_from_code, probe_output_from_user_run};
use tddy_host_service::ssh_config::list_ssh_config_hosts;
use tddy_spawn_api::api::user_processes::UserRunOutput;

/// An in-memory `HostUserFiles` serving paths under a home directory that does not exist on the
/// daemon's own filesystem (simulating `0700 /home/mantas/.ssh` invisible to `tddy`).
struct VirtualUserFiles {
    home: PathBuf,
    files: HashMap<PathBuf, Result<Vec<u8>, String>>,
}

impl HostUserFiles for VirtualUserFiles {
    fn home_dir(&self, _os_user: &str) -> Result<PathBuf, String> {
        Ok(self.home.clone())
    }

    fn read_as_user(&self, _os_user: &str, path: &Path) -> Result<Vec<u8>, String> {
        match self.files.get(path) {
            Some(Ok(bytes)) => Ok(bytes.clone()),
            Some(Err(err)) => Err(err.clone()),
            None => Err(format!(
                "cat: {}: No such file or directory",
                path.display()
            )),
        }
    }

    fn list_files_as_user(&self, _os_user: &str, _dir: &Path) -> Result<Vec<PathBuf>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn list_ssh_config_hosts_parses_config_and_includes_without_in_process_canonicalize() {
    // Given an OS user whose `~/.ssh/config` and included file live under a path unreadable to the
    // daemon process itself (never exists on disk for the daemon)
    let home = PathBuf::from("/nonexistent-daemon-unreadable/mantas");
    let config_path = home.join(".ssh/config");
    let extra_path = home.join(".ssh/extra");
    let mut files = HashMap::new();
    files.insert(
        config_path,
        Ok(b"Include extra\nHost rpi-5\n  HostName 10.4.67.122\n".to_vec()),
    );
    files.insert(extra_path, Ok(b"Host lab-box\n".to_vec()));
    let user_files = VirtualUserFiles { home, files };

    // When listing SSH config hosts as that user
    let listed = list_ssh_config_hosts(&user_files, "mantas")
        .expect("reading via HostUserFiles must not fail on in-process canonicalize");

    // Then both the included alias and the primary alias are returned in order
    assert_eq!(
        listed.aliases,
        vec!["lab-box".to_string(), "rpi-5".to_string()]
    );
}

#[test]
fn list_ssh_config_hosts_returns_empty_when_brokered_cat_reports_missing_file_on_stderr() {
    // Given a fresh host with no `~/.ssh/config`, where brokered `/usr/bin/cat` exits 1 and writes
    // `"No such file or directory"` to stderr
    let home = PathBuf::from("/nonexistent-daemon-unreadable/mantas");
    let config_path = home.join(".ssh/config");
    let cat_error = format_brokered_capture_output(
        Path::new("/usr/bin/cat"),
        UserRunOutput {
            status: 1,
            stdout: Vec::new(),
            stderr: b"/usr/bin/cat: /nonexistent-daemon-unreadable/mantas/.ssh/config: No such file or directory\n"
                .to_vec(),
        },
    )
    .expect_err("non-zero cat produces an Err");
    let mut files = HashMap::new();
    files.insert(config_path, Err(cat_error));
    let user_files = VirtualUserFiles { home, files };

    // When listing SSH config hosts
    let listed = list_ssh_config_hosts(&user_files, "mantas")
        .expect("a missing ~/.ssh/config must yield an empty host list, not an error");

    // Then the host list is empty
    assert!(listed.aliases.is_empty());
}

#[cfg(unix)]
#[test]
fn brokered_probe_output_decodes_nonzero_exit_code_forwards_stderr_and_surfaces_runner_errors() {
    // Given a brokered `gh auth status` run that exits 1 and writes its diagnosis to stderr
    let output = probe_output_from_user_run(Ok(UserRunOutput {
        status: 1,
        stdout: Vec::new(),
        stderr: b"You are not logged into any GitHub hosts.\n".to_vec(),
    }))
    .expect("an exited command yields ProbeOutput");

    // Then exit code 1 is preserved (not misread as killed by SIGHUP) and stderr is forwarded
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "You are not logged into any GitHub hosts.\n"
    );

    // And a brokered transport error surfaces as Err rather than being swallowed into -1
    let err = probe_output_from_user_run(Err("supervisor socket unreachable".to_string()))
        .expect_err("runner transport failure must surface as Err");
    assert!(
        err.contains("supervisor socket unreachable"),
        "expected error to preserve cause, got: {err}"
    );
}

#[cfg(unix)]
#[test]
fn exit_status_from_code_encodes_unix_wait_status_exit_byte() {
    // Given ordinary non-zero exit codes (git config unset = 1, command not found = 127)
    // When converted to ExitStatus
    // Then `.code()` returns the exact exit code and `.success()` matches zero only
    assert!(exit_status_from_code(0).success());
    assert_eq!(exit_status_from_code(0).code(), Some(0));
    assert_eq!(exit_status_from_code(1).code(), Some(1));
    assert_eq!(exit_status_from_code(127).code(), Some(127));
}
