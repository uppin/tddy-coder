//! `tddy_coder::spec_backend_build` — how `--agent <id>` picks and builds a backend from the
//! coding-agent registry (`#agent-tools 16/19`): the transport rule for a spec declaring both
//! `headless` and `acp`, the refusal of a PTY-only agent, the stub, and the reserved assistant
//! names the model registry is fed.
//!
//! Changeset: `docs/dev/1-WIP/2026-11-04-agent-tools-spec-backend.md`. The decided rule: a spec
//! declaring both runs **headless** unless the session or request asks for ACP.
//!
//! The registry is a `<tddyhome>/tools` of the test's own holding `duo`, an agent declared in YAML
//! alone with both a headless and an ACP section. The host is a fixture whose environment names
//! stub binaries; nothing of the real machine resolves.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_workspace_bins::git_stub::git_program;

use pretty_assertions::assert_eq;
use tddy_actions_contract::ToolHost;
use tddy_coder::agent_registry_cli::reserved_agent_ids;
use tddy_coder::spec_backend_build::{build_spec_backend, spec_backend_for, SpecBackendRequest};
use tddy_coder::spec_backend_build::{create_workflow_backend, BackendPorts, BinaryPathFlags};
use tddy_coder::{SharedBackend, SpecializedBackendFactory};
use tddy_coding_agent_specs::CodingAgentRegistry;
use tddy_core::provider_route::HarnessRoute;
use tddy_core::{CodingBackend, SpecTransport};
use tddy_discovery::agent_def::SpecializedAgentDef;

/// An agent no Rust names, declaring both ways to take a turn without a terminal.
const DUO_YAML: &str = r#"schema_version: 1
id: duo
summary: Duo Code — an agent with both a headless and an ACP mode
binary:
  command: duo
  env: TDDY_DUO_CLI
deps: [tddy-tools]
reads: []
run:
  transport: pty
  argv: ["{binary}"]
  env: {}
extensions:
  coding_agent:
    mcp: { kind: unsupported }
    tool_allow: unsupported
    tool_deny: unsupported
    permission_prompt: unsupported
    instructions:
      files: [AGENTS.md]
    hooks: { adapter: unsupported }
    capabilities: []
    models:
      default: duo-1
      curated: [duo-1]
    headless:
      argv: ["{binary}", -p, "{prompt}", --output-format, stream-json]
      adapter: claude-stream-json
    acp:
      command: ["{binary}", acp]
      env: {}
"#;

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

/// A `<tddyhome>` whose `tools/` holds `duo.yaml`, with stubs `duo`, `muse` and `tddy-tools`.
struct ATddyHome {
    dir: tempfile::TempDir,
}

fn a_tddyhome_with_duo() -> ATddyHome {
    let dir = tempfile::tempdir().expect("tddyhome");
    for sub in ["tools", "bin"] {
        std::fs::create_dir(dir.path().join(sub)).expect("tddyhome dir");
    }
    std::fs::write(dir.path().join("tools").join("duo.yaml"), DUO_YAML).expect("duo.yaml");
    for name in ["duo", "muse", "tddy-tools"] {
        let path = dir.path().join("bin").join(name);
        std::fs::write(&path, "#!/bin/sh\nexec cat > /dev/null\n").expect("write stub");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    ATddyHome { dir }
}

impl ATddyHome {
    fn tools_dir(&self) -> PathBuf {
        self.dir.path().join("tools")
    }

    fn host(&self) -> Arc<dyn ToolHost> {
        let bin = |name: &str| {
            self.dir
                .path()
                .join("bin")
                .join(name)
                .to_string_lossy()
                .into_owned()
        };
        Arc::new(AFixtureHost {
            env: BTreeMap::from([
                ("TDDY_DUO_CLI".to_string(), bin("duo")),
                ("TDDY_MUSE_CLI".to_string(), bin("muse")),
                ("TDDY_TOOLS_BINARY".to_string(), bin("tddy-tools")),
            ]),
        })
    }

    fn transport_of(&self, agent: &str, asked: Option<SpecTransport>) -> SpecTransport {
        spec_backend_for(
            &*tddy_coder_cli::wire_agent_files(),
            git_program(),
            &tddy_fs_testing::disk_fs(),
            &self.tools_dir(),
            agent,
            self.host(),
            asked,
        )
        .unwrap_or_else(|e| panic!("`{agent}` builds a spec backend: {e:#}"))
        .transport()
    }

    fn refusal_of(&self, agent: &str, request: SpecBackendRequest) -> String {
        format!(
            "{:#}",
            build_spec_backend(
                &*tddy_coder_cli::wire_agent_files(),
                git_program(),
                &tddy_fs_testing::disk_fs(),
                &self.tools_dir(),
                agent,
                self.host(),
                request
            )
            .expect_err("the agent is refused")
        )
    }
}

/// A route onto an Anthropic-compatible account — any route will do: the stub takes none.
fn an_anthropic_account_route() -> HarnessRoute {
    HarnessRoute {
        env: vec![(
            "ANTHROPIC_BASE_URL".to_string(),
            "https://llm.example.test".to_string(),
        )],
        ..HarnessRoute::default()
    }
}

#[test]
fn an_agent_declaring_both_headless_and_acp_is_built_headless_when_nothing_asks_for_acp() {
    // Given
    let home = a_tddyhome_with_duo();

    // When
    let transport = home.transport_of("duo", None);

    // Then
    assert_eq!(transport, SpecTransport::Headless);
}

#[test]
fn an_agent_declaring_both_headless_and_acp_is_built_over_acp_when_the_session_asks_for_it() {
    // Given
    let home = a_tddyhome_with_duo();

    // When
    let transport = home.transport_of("duo", Some(SpecTransport::Acp));

    // Then
    assert_eq!(transport, SpecTransport::Acp);
}

#[test]
fn a_pty_only_agent_is_refused_naming_it_and_never_built_as_another_agent() {
    // Given
    let home = a_tddyhome_with_duo();

    // When
    let refusal = home.refusal_of("muse", SpecBackendRequest::default());

    // Then
    assert_eq!(
        refusal,
        "agent `muse` declares no `coding_agent.headless` or `coding_agent.acp` section, so it \
         cannot run a workflow turn"
    );
}

#[test]
fn the_stub_agent_builds_the_simulated_response_backend() {
    // Given
    let home = a_tddyhome_with_duo();

    // When
    let backend = build_spec_backend(
        &*tddy_coder_cli::wire_agent_files(),
        git_program(),
        &tddy_fs_testing::disk_fs(),
        &home.tools_dir(),
        "stub",
        home.host(),
        SpecBackendRequest::default(),
    )
    .expect("`stub` builds");

    // Then
    assert_eq!(backend.name(), "stub");
}

#[test]
fn the_stub_agent_refuses_a_provider_route() {
    // Given
    let home = a_tddyhome_with_duo();

    // When
    let refusal = home.refusal_of(
        "stub",
        SpecBackendRequest {
            provider_route: Some(an_anthropic_account_route()),
            ..SpecBackendRequest::default()
        },
    );

    // Then
    assert_eq!(
        refusal,
        "the stub backend cannot run on a provider account: it makes no provider call"
    );
}

#[test]
fn the_reserved_assistant_names_are_every_registry_agent_then_stub() {
    // Given
    let home = a_tddyhome_with_duo();
    let registry = CodingAgentRegistry::load(&tddy_fs_testing::DiskFs, &home.tools_dir())
        .expect("the registry loads");

    // When
    let reserved = reserved_agent_ids(&registry);

    // Then — PTY-only `muse` and `warp` too: each is a session type `--agent` already means
    let expected: Vec<String> = [
        "antigravity",
        "claude",
        "claude-acp",
        "codex",
        "codex-acp",
        "cursor",
        "duo",
        "muse",
        "opencode",
        "oz",
        "warp",
        "stub",
    ]
    .iter()
    .map(|id| id.to_string())
    .collect();
    assert_eq!(reserved, expected);
}

// --- `create_workflow_backend` with no def carried for the name ----------------------------------

/// The specialized-backend factory of a run that carries no def: nothing may be built from one.
struct NoSpecializedBackends;

impl SpecializedBackendFactory for NoSpecializedBackends {
    fn backend_from_def(
        &self,
        def: &SpecializedAgentDef,
        _fs: Arc<dyn tddy_fs::Fs>,
    ) -> SharedBackend {
        panic!("no def is carried, so none is built: {}", def.name)
    }
}

#[test]
fn an_agent_that_is_neither_a_backend_nor_a_resolved_def_is_refused() {
    // Given — the name a registry assistant would have, with no def carried for it
    let defs: Vec<SpecializedAgentDef> = Vec::new();

    // When
    let error = create_workflow_backend(
        BackendPorts {
            git: git_program(),
            fs: &tddy_fs_testing::disk_fs(),
            tool_host: std::sync::Arc::new(
                tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
            ),
            agents: tddy_coder_cli::wire_agent_files(),
        },
        "repo-explorer",
        BinaryPathFlags::default(),
        std::path::Path::new("/nonexistent/tools"),
        &defs,
        None,
        &NoSpecializedBackends,
    )
    .expect_err("an unresolvable agent must not silently become Claude");

    // Then
    assert_eq!(
        error.to_string(),
        "unknown agent \"repo-explorer\": no coding agent of that id can run a workflow turn \
         on this host. Known agents: claude, claude-acp, codex, codex-acp, cursor, opencode, \
         oz, stub",
    );
}

/// A host that knows nothing of the real machine: its `PATH` is one directory holding an
/// executable stub `claude` and `tddy-tools`, and it has no environment.
struct AHostWithStubAgentTools {
    bin: tempfile::TempDir,
}

impl AHostWithStubAgentTools {
    fn new() -> Self {
        let bin = tempfile::tempdir().expect("stub bin dir");
        for name in ["claude", "tddy-tools"] {
            let path = bin.path().join(name);
            tddy_fs_testing::Fs::write(&tddy_fs_testing::DiskFs, &path, b"#!/bin/sh\nexit 0\n")
                .expect("stub binary");
            tddy_fs_testing::Fs::set_mode(&tddy_fs_testing::DiskFs, &path, 0o755)
                .expect("stub binary mode");
        }
        Self { bin }
    }
}

impl ToolHost for AHostWithStubAgentTools {
    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        vec![self.bin.path().to_path_buf()]
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }
}

#[test]
fn the_default_claude_backend_is_still_selectable_by_name() {
    // Given — a host whose `claude` and `tddy-tools` are stubs, so nothing of this machine's
    // installed tools is consulted
    let defs: Vec<SpecializedAgentDef> = Vec::new();
    let host = std::sync::Arc::new(AHostWithStubAgentTools::new());

    // When
    let backend = create_workflow_backend(
        BackendPorts {
            git: git_program(),
            fs: &tddy_fs_testing::disk_fs(),
            tool_host: host,
            agents: tddy_coder_cli::wire_agent_files(),
        },
        "claude",
        BinaryPathFlags::default(),
        std::path::Path::new("/nonexistent/tools"),
        &defs,
        None,
        &NoSpecializedBackends,
    )
    .expect("'claude' names a coding backend");

    // Then
    assert_eq!(backend.name(), "claude");
}
