//! `--exec-plan <file>`: the runner's generic tool mode — exec a rendered argv with a declared env
//! and files, knowing nothing of which tool it is.
//!
//! Feature: `docs/ft/daemon/claude-cli-session.md` § The jail from the `claude` tool definition (`#agent-tools 5/12`).
//!
//! The daemon's jail launcher (`tddy_agent_launch::jail_launch`) renders a tool's argv, env and
//! slot files from its definition and writes them here as JSON; the runner writes the files, sets
//! the env, and spawns the argv in its PTY. What only the agent modes had — the egress proxy env
//! and `TDDY_SECRET_*` resolution — is applied exactly as they apply it, so the process sees an
//! ordinary environment and no `--claude-*` flag ever reaches the runner.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};

use crate::api::ExecPlan;
use crate::runner::{
    egress_proxy_env, finish_runner_run, prepare_runner_boot, resolve_secret_envs,
    run_sandbox_runner_inner, spawn_generic_pty, PtyState, SandboxRunnerArgs, SandboxSessionRelay,
};

/// The prefix of the runner's own control variables (`TDDY_SANDBOX_SESSION_ID`, the tool-IPC socket,
/// the egress directory). The process the plan runs is not told it is sandboxed, so none reaches it.
const RUNNER_CONTROL_PREFIX: &str = "TDDY_SANDBOX_";

/// The prefix of an out-of-band secret reference, resolved by [`resolve_secret_envs`].
const SECRET_PREFIX: &str = "TDDY_SECRET_";

/// The process's environment: `jail_env` (the runner's own, as the jail set it), then
/// [`ExecPlan::env`] with every `TDDY_SECRET_<NAME>` resolved to `<NAME>` and its file unlinked
/// (the same resolution `resolve_secret_envs` gives the agent modes), then — when
/// [`ExecPlan::egress_shim`] is set — the proxy env for `shim_port` in both casings, with loopback
/// bypassed.
fn child_env(
    plan: &ExecPlan,
    fs: &dyn tddy_fs_contract::Fs,
    jail_env: &BTreeMap<String, String>,
    shim_port: u16,
) -> BTreeMap<String, String> {
    let mut env = jail_env.clone();
    env.extend(plan.env.clone());
    let secrets = resolve_secret_envs(fs, &env);
    env.retain(|name, _| !name.starts_with(SECRET_PREFIX));
    env.extend(secrets);
    if plan.egress_shim {
        env.extend(egress_proxy_env(Some(shim_port)));
    }
    env
}

/// Write [`ExecPlan::files`], creating the directories above each.
fn write_files(plan: &ExecPlan) -> Result<()> {
    let fs = crate::runner::runner_fs();
    for file in &plan.files {
        if let Some(parent) = file.path.parent() {
            fs.create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        fs.write(&file.path, &file.contents)
            .with_context(|| format!("write plan file {}", file.path.display()))?;
    }
    Ok(())
}

fn read_plan(path: &Path) -> Result<ExecPlan> {
    let json = crate::runner::runner_fs()
        .read_to_string(path)
        .with_context(|| format!("read exec plan {}", path.display()))?;
    let plan: ExecPlan = serde_json::from_str(&json)
        .with_context(|| format!("parse exec plan {}", path.display()))?;
    anyhow::ensure!(
        !plan.argv.is_empty(),
        "exec plan {} has an empty argv",
        path.display()
    );
    Ok(plan)
}

/// Run the plan at `plan` under `args`: the same boot, `SessionChannel` server and egress shim as
/// [`crate::run_sandbox_runner`], then write [`ExecPlan::files`] and spawn [`ExecPlan::argv`] in the
/// PTY with the environment `child_env` renders. The in-jail tool-IPC server is served as in the agent modes,
/// because the plan's argv registers a `tddy-tools --mcp` server that dials it; no agent argv is
/// built here: the plan's argv already registers whatever server its tool declares.
pub async fn run_exec_plan(
    args: SandboxRunnerArgs,
    plan: PathBuf,
    fs: Arc<dyn tddy_fs_contract::Fs>,
) -> Result<()> {
    crate::runner::set_runner_fs(fs);
    prepare_runner_boot("run_exec_plan", &args);
    let result = match read_plan(&plan) {
        Ok(plan) => run_sandbox_runner_inner(args, Some(plan)).await,
        Err(e) => Err(e),
    };
    finish_runner_run("run_exec_plan", result)
}

/// Write `plan`'s files and spawn its argv in a PTY at `cwd`. The child's environment is the
/// runner's own without its control variables ([`RUNNER_CONTROL_PREFIX`]), plus the plan's, plus the
/// proxy env when the plan asks for the shim and the jail started one.
pub(crate) fn spawn_exec_plan_pty(
    plan: &ExecPlan,
    cwd: PathBuf,
    shim_port: Option<u16>,
    relay: Arc<SandboxSessionRelay>,
    initial_cols: u16,
    initial_rows: u16,
) -> Result<(PtyState, std::sync::mpsc::Receiver<i32>)> {
    write_files(plan)?;
    let jail_env: BTreeMap<String, String> = std::env::vars()
        .filter(|(name, _)| !name.starts_with(RUNNER_CONTROL_PREFIX))
        .collect();
    // A `none` egress policy starts no shim, so a plan asking for one gets no proxy at all.
    let env = match shim_port {
        Some(port) => child_env(plan, &*crate::runner::runner_fs(), &jail_env, port),
        None => child_env(
            &ExecPlan {
                egress_shim: false,
                ..plan.clone()
            },
            &*crate::runner::runner_fs(),
            &jail_env,
            0,
        ),
    };
    spawn_generic_pty(
        plan.argv.clone(),
        cwd,
        Some(env),
        relay,
        initial_cols,
        initial_rows,
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const SHIM_PORT: u16 = 47_123;
    const SHIM: &str = "http://127.0.0.1:47123";

    fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn a_plan(env: &[(&str, &str)], egress_shim: bool) -> ExecPlan {
        ExecPlan {
            argv: vec!["/usr/local/bin/claude".to_string()],
            env: vars(env),
            files: Vec::new(),
            egress_shim,
        }
    }

    #[test]
    fn a_plan_asking_for_the_shim_gets_the_proxy_env_in_both_casings_on_top_of_its_own() {
        // Given
        let jail_env = vars(&[("TMPDIR", "/jail/tmp")]);
        let plan = a_plan(&[("HOME", "/tddy/homes/claude")], true);

        // When
        let env = child_env(&plan, &tddy_fs_testing::DiskFs, &jail_env, SHIM_PORT);

        // Then
        assert_eq!(
            env,
            vars(&[
                ("TMPDIR", "/jail/tmp"),
                ("HOME", "/tddy/homes/claude"),
                ("HTTPS_PROXY", SHIM),
                ("HTTP_PROXY", SHIM),
                ("https_proxy", SHIM),
                ("http_proxy", SHIM),
                ("NO_PROXY", "127.0.0.1,localhost"),
                ("no_proxy", "127.0.0.1,localhost"),
            ])
        );
    }

    #[test]
    fn a_plan_asking_for_no_shim_gets_no_proxy_env_and_keeps_its_own() {
        // Given
        let jail_env = vars(&[("TMPDIR", "/jail/tmp")]);
        let plan = a_plan(&[("HOME", "/tddy/homes/claude")], false);

        // When
        let env = child_env(&plan, &tddy_fs_testing::DiskFs, &jail_env, SHIM_PORT);

        // Then
        assert_eq!(
            env,
            vars(&[("TMPDIR", "/jail/tmp"), ("HOME", "/tddy/homes/claude")])
        );
    }

    #[test]
    fn a_tddy_secret_file_is_resolved_to_its_real_name_and_unlinked() {
        // Given
        let scratch = tempfile::tempdir().unwrap();
        let secret_file = scratch.path().join("secret-CLAUDE_CODE_OAUTH_TOKEN");
        std::fs::write(&secret_file, "the-oauth-token").unwrap();
        let plan = a_plan(
            &[
                (
                    "TDDY_SECRET_CLAUDE_CODE_OAUTH_TOKEN",
                    secret_file.to_str().unwrap(),
                ),
                ("HOME", "/tddy/homes/claude"),
            ],
            false,
        );

        // When
        let env = child_env(&plan, &tddy_fs_testing::DiskFs, &BTreeMap::new(), SHIM_PORT);

        // Then
        assert_eq!(
            env,
            vars(&[
                ("CLAUDE_CODE_OAUTH_TOKEN", "the-oauth-token"),
                ("HOME", "/tddy/homes/claude"),
            ])
        );
        assert!(
            !secret_file.exists(),
            "the secret file is unlinked once read"
        );
    }
}
