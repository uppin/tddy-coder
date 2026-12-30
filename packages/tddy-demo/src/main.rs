//! tddy-demo — Same app as tddy-coder, with StubBackend.
//!
//! Identical TUI, CLI, and workflow. Only the backend differs (StubBackend).
//! Uses tddy-coder lib with DemoArgs (agent: stub only).

use std::env;

use clap::Parser;
use std::sync::Arc;

use tddy_coder::participant_host::NoParticipantHost;
use tddy_coder::{
    load_config, merge_config_into_args, run_main, Args, DemoArgs, RunEngines, RunGit,
    SpecializedAgentPorts,
};

fn main() {
    // Once, before anything dispatches: the toolcall relay speaks this framing over its socket.
    tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing())
        .expect("the stdio framing is installed once, at startup");
    // The build engine this binary runs: the relayed `build`/`build-list` toolcalls and the
    // session's build-catalog provider serve through it.
    let build_engine = std::sync::Arc::new(tddy_build::TddyBuildEngine::plain(
        std::sync::Arc::new(tddy_fs::DiskFs),
        std::sync::Arc::new(tddy_task::TaskRegistryFactory),
        std::sync::Arc::new(tddy_actions::ProcessRuntime),
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
            std::sync::Arc::new(tddy_fs::DiskFs),
        )),
    ));
    tddy_coder_cli::build_executor::register(build_engine.clone());
    let mut cli_args: Vec<String> = env::args().collect();
    let has_agent = cli_args
        .iter()
        .skip(1)
        .position(|a| a == "--agent" || a == "-a");
    if has_agent.is_none() {
        cli_args.insert(1, "stub".to_string());
        cli_args.insert(1, "--agent".to_string());
    }
    let has_tddy_data_dir = cli_args.iter().skip(1).any(|a| a == "--tddy-data-dir");
    if !has_tddy_data_dir {
        let demo_dir = env::temp_dir().join("tddy-demo");
        cli_args.insert(1, demo_dir.to_str().unwrap_or("/tmp/tddy-demo").to_string());
        cli_args.insert(1, "--tddy-data-dir".to_string());
    }
    let demo_args = DemoArgs::parse_from(cli_args);
    let config_path = demo_args.config.clone();
    let mut args: Args = demo_args.into();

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

    // The demo wires no room transport: a LiveKit flag is refused when it asks to join.
    run_main(
        RunGit {
            program: git,
            plumbing: Arc::new(tddy_git::GitCli),
        },
        &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
        args,
        Arc::new(NoParticipantHost),
        RunEngines {
            build_engine,
            tasks_factory: std::sync::Arc::new(tddy_task::TaskRegistryFactory)
                as std::sync::Arc<dyn tddy_task::TasksFactory>,
            plugins: std::sync::Arc::new(tddy_build_plugins::plugin_registry()),
        },
        specialized_agent_ports(),
    );
}

/// The discovery ports this binary's specialized-agent runs go through — the same wiring the
/// `tddy-coder` binary does, though a demo run selects the stub agent anyway.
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
