//! The one way a test writes a script that something will later exec.
//!
//! A freshly written executable pays a first-execution scan on macOS (about 2.4 s measured, against
//! about 20 ms afterwards, and worse under host load), so a stand-in or stub written here and then
//! timed from its first real exec would spend that scan inside whatever window the test measures.
//! [`write_executable_script`] therefore runs a `#!/bin/sh` script once, untimed, before it returns.

use std::path::Path;

/// The line a `#!/bin/sh` script carries so the warm-up exec runs nothing of it: no run is recorded,
/// no pid file written.
const WARM_UP_GUARD: &str = "if [ -n \"$TDDY_FIXTURE_WARMUP\" ]; then exit 0; fi\n";

/// Writes `contents` to `path`, marks it executable and, for a `#!/bin/sh` script, execs it once
/// (guarded, so none of its body runs) so the first-execution scan is paid here and not inside a window
/// a test measures. A script with another interpreter line is written as given and not warmed.
///
/// Nothing in this process ever holds a write fd to `path`. `fork` hands the child every descriptor the
/// forking process has open, and a child that does not exec — a forked worker keeps running its parent's
/// image — holds them for its whole life. So a write fd this process holds while a sibling test forks can
/// end up in that sibling's child, and Linux then answers this process's later `execve` of `path` with
/// `ETXTBSY` ("Text file busy") for as long as that child lives. Writing through a short-lived `/bin/sh`
/// child that opens the file itself means no write fd to it ever exists here to inherit. Renaming a fully
/// written temp file into place does not help: the inherited fd names the inode, not the path. The warm-up
/// exec runs right after the writer child has exited, with no retry, which would only hide a regression of
/// that race.
pub fn write_executable_script(path: &Path, contents: &str) {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let (contents, warm) = match contents.strip_prefix("#!/bin/sh\n") {
        Some(body) => (format!("#!/bin/sh\n{WARM_UP_GUARD}{body}"), true),
        None => (contents.to_string(), false),
    };
    let mut writer = Command::new("/bin/sh")
        .arg("-c")
        .arg("cat > \"$1\"")
        // `sh`: $0, so the script path stays $1.
        .arg("sh")
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn the writer for {path:?}: {e}"));
    writer
        .stdin
        .take()
        .expect("the writer's stdin is piped")
        .write_all(contents.as_bytes())
        .unwrap_or_else(|e| panic!("feed the writer for {path:?}: {e}"));
    let status = writer
        .wait()
        .unwrap_or_else(|e| panic!("wait for the writer of {path:?}: {e}"));
    assert!(status.success(), "the writer of {path:?} exited {status}");
    make_executable(path);
    if warm {
        warm_up(path);
    }
}

fn warm_up(path: &Path) {
    let warmed = std::process::Command::new(path)
        .env("TDDY_FIXTURE_WARMUP", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap_or_else(|error| panic!("the freshly written script warms up: {error}"));
    assert!(
        warmed.status.success(),
        "the warm-up of {} exited {}: {}",
        path.display(),
        warmed.status,
        String::from_utf8_lossy(&warmed.stderr)
    );
}

/// Marks `path` executable by everyone (`0o755`).
pub fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("chmod +x {}: {e}", path.display()));
    }
    #[cfg(not(unix))]
    let _ = path;
}
