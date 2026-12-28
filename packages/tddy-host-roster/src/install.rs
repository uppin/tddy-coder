//! Installing a host's cached launch scripts on that host and probing them there
//! (#host-launch 2/5). The probe is dry: it starts no agent and creates no worktree.

use tddy_remote_shell_api::api::{ExecOutput, ExecRequest, RemoteShell};

use crate::model::{HostLaunchScriptSet, RosterError};

/// Where launch scripts live on a target.
pub const LAUNCH_BIN_DIR: &str = "~/.tddy/bin";

/// The start script's file name on a target.
pub const START_SCRIPT_NAME: &str = "tddy-start-session";

/// What a successful install did: the scripts now on the host and the probe's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchInstallOutcome {
    pub installed: Vec<crate::model::HostLaunchScript>,
    pub probe_output: String,
}

/// Install every script of `set` into [`LAUNCH_BIN_DIR`] through `shell` (each body on
/// its install command's stdin), then run the start script's `--probe`. A set with no
/// scripts fails and makes no call; a failed write or probe fails carrying its stderr.
pub async fn install_launch_scripts(
    shell: &dyn RemoteShell,
    set: &HostLaunchScriptSet,
) -> Result<LaunchInstallOutcome, RosterError> {
    if set.scripts.is_empty() {
        return Err(RosterError::NoLaunchScripts(set.host_id.clone()));
    }
    for script in &set.scripts {
        let output = shell
            .exec(ExecRequest::new(install_command(&script.name)).with_stdin(script.body.clone()))
            .await
            .map_err(|err| {
                RosterError::Source(format!(
                    "install {} on host {}: {err}",
                    script.name, set.host_id
                ))
            })?;
        failed_output(
            &format!("install {} on host {}", script.name, set.host_id),
            &output,
        )?;
    }
    let probe_output = probe_launch_scripts(shell).await?;
    Ok(LaunchInstallOutcome {
        installed: set.scripts.clone(),
        probe_output,
    })
}

/// Run only the start script's `--probe` on the host and return its output.
pub async fn probe_launch_scripts(shell: &dyn RemoteShell) -> Result<String, RosterError> {
    let output = shell
        .exec(ExecRequest::new(probe_command()))
        .await
        .map_err(|err| RosterError::Source(format!("probe the installed launch scripts: {err}")))?;
    failed_output("probe the installed launch scripts", &output)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A non-zero `output` as the roster's failure, in its stderr's own words; an empty stderr
/// still names the status, so a silent failure is not a silent error.
fn failed_output(what: &str, output: &ExecOutput) -> Result<(), RosterError> {
    if output.status == 0 {
        return Ok(());
    }
    let trimmed = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if trimmed.is_empty() {
        return Err(RosterError::Source(format!(
            "{what}: the command exited with status {}",
            output.status
        )));
    }
    Err(RosterError::Source(format!("{what}: {trimmed}")))
}

/// The shell command that installs `name` from its stdin and makes it executable.
/// Only the name is quoted (single quotes, with `'` escaped): the leading `~` must stay
/// unquoted for tilde expansion, and an unquoted name with spaces or shell metacharacters
/// would split or execute instead of installing literally.
pub fn install_command(name: &str) -> String {
    let quoted = format!("'{}'", name.replace('\'', "'\\''"));
    format!(
        "mkdir -p {LAUNCH_BIN_DIR} && cat > {LAUNCH_BIN_DIR}/{quoted} && chmod +x {LAUNCH_BIN_DIR}/{quoted}"
    )
}

/// The shell command that probes the installed start script.
pub fn probe_command() -> String {
    format!("{LAUNCH_BIN_DIR}/{START_SCRIPT_NAME} --probe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_command_quotes_a_name_with_spaces_and_metacharacters() {
        let command = install_command("my script; rm -rf ~");

        assert!(
            command.contains("'my script; rm -rf ~'"),
            "the name must install literally: {command}"
        );
    }

    #[test]
    fn install_command_escapes_single_quotes_in_the_name() {
        let command = install_command("o'clock");

        assert!(
            command.contains(r#"'o'\''clock'"#),
            "a quote must not end the quoting: {command}"
        );
    }

    #[test]
    fn install_command_leaves_the_bin_dir_unquoted_for_tilde_expansion() {
        let command = install_command("tddy-start-session");

        assert!(
            command.starts_with("mkdir -p ~/.tddy/bin "),
            "the leading ~ must stay unquoted: {command}"
        );
    }
}
