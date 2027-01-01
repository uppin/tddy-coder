//! tddy-coder CLI binary.

use std::sync::Arc;

use clap::Parser;
use tddy_coder::{
    load_config, merge_config_into_args, run_main, Args, CoderArgs, RunGit, SpecializedAgentPorts,
};
use tddy_coder_cli::{wire_engines, LiveKitParticipantHost};

/// When Codex runs `BROWSER <url>` with `TDDY_CODEX_OAUTH_OUT` set (during `codex exec` or
/// `codex login`), write the authorize URL and exit without starting the full CLI (see
/// `spawn_codex_oauth_login`, LiveKit participant metadata).
fn codex_oauth_browser_hook_early_exit() {
    let args: Vec<String> = std::env::args().collect();
    if std::env::var_os("TDDY_CODEX_OAUTH_OUT").is_none() {
        return;
    }
    let Some(url) = args
        .iter()
        .skip(1)
        .find(|a| a.starts_with("https://"))
        .map(String::as_str)
    else {
        return;
    };
    let Ok(out) = std::env::var("TDDY_CODEX_OAUTH_OUT") else {
        return;
    };
    if out.trim().is_empty() {
        return;
    }
    if let Err(e) = tddy_fs::Fs::write(&tddy_fs::DiskFs, std::path::Path::new(&out), url.as_bytes())
    {
        eprintln!(
            "tddy-coder: codex oauth hook could not write {}: {}",
            out, e
        );
        std::process::exit(1);
    }
    std::process::exit(0);
}

fn main() {
    codex_oauth_browser_hook_early_exit();
    // Once, before anything dispatches: the toolcall relay speaks this framing over its socket.
    tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing())
        .expect("the stdio framing is installed once, at startup");
    let engines = wire_engines(Arc::new(tddy_fs::DiskFs));
    let coder_args = CoderArgs::parse();
    let config_path = coder_args.config.clone();
    let mut args: Args = coder_args.into();

    if let Some(ref path) = config_path {
        match load_config(&tddy_fs::DiskFs, path) {
            Ok(config) => merge_config_into_args(&mut args, config),
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    }

    let git = match tddy_git_exec::resolved_git_program() {
        Ok(git) => git,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    run_main(
        RunGit {
            program: git,
            plumbing: Arc::new(tddy_git::GitCli),
            worktrees: tddy_core::git_session_worktree_setup,
        },
        &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
        args,
        Arc::new(LiveKitParticipantHost),
        engines,
        specialized_agent_ports(),
    );
}

/// The discovery ports this binary's specialized-agent runs go through: the canonical
/// `<tddyhome>/agents` read, and the discovery backend a resolved def is built from.
fn specialized_agent_ports() -> SpecializedAgentPorts {
    struct DiscoverySpecializedBackends;

    impl tddy_coder::SpecializedBackendFactory for DiscoverySpecializedBackends {
        fn backend_from_def(
            &self,
            def: &tddy_discovery::agent_def::SpecializedAgentDef,
            fs: Arc<dyn tddy_fs::Fs>,
        ) -> tddy_coder::SharedBackend {
            tddy_coder::SharedBackend::from_arc(Arc::new(
                tddy_discovery::backend::SpecializedAgentBackend::from_def(def, fs),
            ))
        }
    }

    SpecializedAgentPorts {
        agent_defs: Arc::new(tddy_discovery::agent_def::DirectoryAgentDefs),
        backends: Arc::new(DiscoverySpecializedBackends),
    }
}
