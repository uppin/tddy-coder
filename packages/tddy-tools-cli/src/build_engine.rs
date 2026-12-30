//! The local build engine the `build` / `build-list` subcommands run on: the engine this
//! binary's wiring constructs and hands to `tddy_bsp::build_cli`.

use anyhow::Result;
use async_trait::async_trait;
use std::path::Path;
use std::sync::Arc;

/// The `TDDY_SOCKET` relay `build` / `build-list` send their requests through: the toolcall client.
pub struct SocketToolcallRelay;

#[async_trait]
impl tddy_bsp::build_cli::ToolcallRelay for SocketToolcallRelay {
    async fn dispatch(
        &self,
        socket_path: &Path,
        request: serde_json::Value,
    ) -> std::result::Result<serde_json::Value, String> {
        tddy_toolcall::toolcall::dispatch_toolcall(socket_path, request).await
    }
}

/// The engine the `build` / `build-list` subcommands run on: the built-ins with
/// `<tddyhome>/tools` overrides, read against this process, resolving against the host's
/// `ProcessToolHost`. A `sandbox: true` action, or every action of a `--hermetic` run, is
/// jailed under `<tddyhome>/build-jails` by the daemon sandbox's `DaemonActionSandbox`.
pub fn local_build_engine() -> Result<std::sync::Arc<dyn tddy_build::BuildEngine>> {
    use tddy_build::TddyBuildEngine;

    let fs = std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>;
    let tools = local_build_tools(Arc::clone(&fs))?;
    Ok(std::sync::Arc::new(TddyBuildEngine::with_tools(
        fs,
        std::sync::Arc::new(tddy_task::TaskRegistryFactory),
        std::sync::Arc::new(tddy_actions::ProcessRuntime),
        tools,
    )))
}

/// The tools a local build resolves against: the built-ins with `<tddyhome>/tools` overrides,
/// read against this process. A `sandbox: true` action, or every action of a `--hermetic` run,
/// is jailed under `<tddyhome>/build-jails`.
fn local_build_tools(
    fs: std::sync::Arc<dyn tddy_fs::Fs>,
) -> Result<tddy_build::executor::BuildTools> {
    let home = tddy_home()?;
    let tools = tddy_build::executor::BuildTools::load(
        fs.as_ref(),
        &home.join("tools"),
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(Arc::clone(&fs))),
    )
    .map_err(|e: tddy_build::BuildError| anyhow::anyhow!(e.to_string()))?;
    Ok(tools.with_sandbox(std::sync::Arc::new(
        tddy_daemon_sandbox::build_action_sandbox::DaemonActionSandbox::new(
            std::sync::Arc::new(tddy_fs::DiskFs),
            home.join("build-jails"),
            std::sync::Arc::new(tddy_sandbox::SandboxEffects).ports(),
        ),
    )))
}

/// The tddy home a local build reads from: `TDDY_DATA_DIR` when it is set, else the profile default,
/// else `$HOME/.tddy` — the rule the daemon resolves its data directory by. Absolute, because a
/// jail's directories must be.
fn tddy_home() -> Result<std::path::PathBuf> {
    let home = match std::env::var_os("TDDY_DATA_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => std::path::PathBuf::from(dir),
        None => match tddy_core::output::default_tddy_data_dir() {
            Some(dir) => dir,
            None => std::path::PathBuf::from(
                std::env::var_os("HOME")
                    .ok_or_else(|| anyhow::anyhow!("neither TDDY_DATA_DIR nor HOME is set"))?,
            )
            .join(".tddy"),
        },
    };
    if home.is_absolute() {
        Ok(home)
    } else {
        Ok(std::env::current_dir()?.join(home))
    }
}
