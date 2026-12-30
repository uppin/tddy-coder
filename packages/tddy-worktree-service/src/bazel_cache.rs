//! Deleting the Bazel caches of worktrees that were removed or cleared, and collecting the ones shared
//! by every worktree of a host.
//!
//! Bazel keeps an output base per workspace path, tens of gigabytes each, outside the worktree, and
//! nothing deletes it when the worktree goes. `bazel_cache_gc.sh` does, and holds the whole policy: it
//! is one POSIX script because it must also run where there is no daemon, no checkout and no tddy
//! binary — a session target, or another OS user's account — reached only through a [`RemoteShell`].
//!
//! Nothing here fails its caller: a cache that could not be deleted costs disk, not work.
//!
//! Guide: docs/dev/guides/bazel.md § Keeping them from filling the disk.

use std::path::Path;
use std::time::Duration;

use tddy_remote_shell_api::api::{ExecRequest, RemoteShell};

const SCRIPT: &str = include_str!("bazel_cache_gc.sh");

/// How often the daemon collects the Bazel caches of its own host.
const COLLECT_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Delete the Bazel output base of `worktree`, which was removed or cleared on the machine `shell`
/// reaches.
pub async fn release_via_shell(shell: &dyn RemoteShell, worktree: &str) {
    let command = format!(
        "sh -s -- release {}",
        tddy_ssh_key_login_run::shell_single_quote(worktree)
    );
    let released = shell
        .exec(ExecRequest::new(command).with_stdin(SCRIPT))
        .await
        .and_then(|output| output.success_or_exited());
    match released {
        Ok(output) => log_report(&output.stdout),
        Err(error) => log::warn!(
            "the Bazel output base of {worktree} could not be released on {}: {error}",
            shell.address()
        ),
    }
}

/// Delete the Bazel output base of `worktree`, which was removed or cleared on this host.
pub fn release_on_this_host(worktree: &Path) {
    run_on_this_host(&["release".as_ref(), worktree.as_os_str()]);
}

/// Collect this host's Bazel caches every hour, for as long as the daemon runs. The first collection
/// is an hour after the start.
pub async fn collect_periodically() {
    let mut ticker = tokio::time::interval(COLLECT_INTERVAL);
    ticker.tick().await; // consume the immediate first tick
    loop {
        ticker.tick().await;
        let collected = tokio::task::spawn_blocking(|| run_on_this_host(&["gc".as_ref()])).await;
        if let Err(error) = collected {
            log::warn!("the Bazel cache collection did not finish: {error}");
        }
    }
}

fn run_on_this_host(args: &[&std::ffi::OsStr]) {
    let output = std::process::Command::new("sh")
        .args(["-c", SCRIPT, "bazel-cache-gc"])
        .args(args)
        .stdin(std::process::Stdio::null())
        .output();
    match output {
        Ok(output) if output.status.success() => log_report(&output.stdout),
        Ok(output) => log::warn!(
            "the Bazel cache collection failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim_end()
        ),
        Err(error) => log::warn!("the Bazel cache collection could not be run: {error}"),
    }
}

/// What the script says it deleted or kept.
fn log_report(stdout: &[u8]) {
    for line in String::from_utf8_lossy(stdout).lines() {
        log::info!("{line}");
    }
}
