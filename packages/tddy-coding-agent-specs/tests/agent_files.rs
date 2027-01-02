//! `SpecAgentFiles`: what a run is told about the tool files of its host.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_actions_contract::ToolHost;
use tddy_agent_backend_api::api::adapters::{
    ConversationIdAdapter, LaunchAdapterRegistry, ModelsAdapter, ResumeTokenAdapter, StreamAdapter,
    StreamAdapterRegistry,
};
use tddy_coding_agent_specs::agent_files::SpecAgentFiles;
use tddy_coding_agent_specs::api::agent_files::AgentFiles;

/// A build with no adapter: neither a session type nor an ACP launch reads one.
#[derive(Debug)]
struct NoAdapters;

impl StreamAdapterRegistry for NoAdapters {
    fn get(&self, _name: &str) -> Option<Arc<dyn StreamAdapter>> {
        None
    }

    fn contains(&self, _name: &str) -> bool {
        false
    }

    fn names(&self) -> Vec<String> {
        Vec::new()
    }
}

impl LaunchAdapterRegistry for NoAdapters {
    fn models(&self, _name: &str) -> Option<Arc<dyn ModelsAdapter>> {
        None
    }

    fn resume_token(&self, _name: &str) -> Option<Arc<dyn ResumeTokenAdapter>> {
        None
    }

    fn conversation_id(&self, _name: &str) -> Option<Arc<dyn ConversationIdAdapter>> {
        None
    }

    fn conversation_id_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn models_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn resume_token_names(&self) -> Vec<String> {
        Vec::new()
    }
}

/// A host with nothing of the real machine: the env it is given, and executable files.
struct AFixtureHost {
    env: BTreeMap<String, String>,
}

impl ToolHost for AFixtureHost {
    fn env_var(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }
}

fn the_agent_files() -> SpecAgentFiles {
    SpecAgentFiles::new(Arc::new(NoAdapters), Arc::new(NoAdapters))
}

#[test]
fn two_tools_with_the_tddy_coder_launch_leave_no_session_type_for_the_coder() {
    // Given — a tool file beside the built-in `tddy-coder` declaring the same launch
    let tools = tempfile::tempdir().expect("tools dir");
    std::fs::write(
        tools.path().join("second-coder.yaml"),
        "schema_version: 1\nid: second-coder\nsummary: a second workflow tool\n\
         binary:\n  command: second-coder\ndeps: []\nreads: []\nextensions:\n  session:\n    \
         session_type: second-tool\n    launch: tddy_coder\n    label: Second\n",
    )
    .expect("second-coder.yaml");

    // When
    let agents = the_agent_files()
        .load(&*tddy_fs_testing::disk_fs(), tools.path())
        .expect("the tool files load");

    // Then
    assert_eq!(agents.tddy_coder_session_type(), None);
}

#[test]
fn an_acp_launch_names_the_hooks_adapter_its_spec_names() {
    // Given — a host on which `codex-acp` and its deps are stubs
    let home = tempfile::tempdir().expect("home");
    let stub = |name: &str| {
        let path = home.path().join(name);
        std::fs::write(&path, "#!/bin/sh\n").expect("write stub");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path.to_string_lossy().into_owned()
    };
    let host = AFixtureHost {
        env: BTreeMap::from([
            ("TDDY_CODEX_ACP_CLI".to_string(), stub("codex-acp")),
            ("TDDY_CODEX_CLI".to_string(), stub("codex")),
            ("TDDY_TOOLS_BINARY".to_string(), stub("tddy-tools")),
        ]),
    };

    // When
    let launch = the_agent_files()
        .acp(
            &*tddy_fs_testing::disk_fs(),
            &home.path().join("tools"),
            "codex-acp",
            &host,
        )
        .unwrap_or_else(|e| panic!("codex-acp resolves: {e}"));

    // Then
    assert_eq!(launch.hooks_adapter.as_deref(), Some("codex-acp-login"));
}
