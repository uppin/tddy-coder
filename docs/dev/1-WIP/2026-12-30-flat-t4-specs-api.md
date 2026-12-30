# flat-t4 n55: coding-agent specs behind an api (#flat-t4 55)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-coding-agent-specs` gets an `api/`: the values of an agent's spec, and one lookup port, `CodingAgents`.
- The registry, the YAML loading and validation, and everything that renders a launch stay in the module.
- `tddy-coding-subagent`, `tddy-session-agents`, `tddy-telegram-control` and `tddy-tool-engine` name only that api.
- No behaviour changes.

## Rows cut

| Row | Edge |
|---|---|
| P88 | `tddy-coding-subagent` -> `tddy-coding-agent-specs` |
| P258 | `tddy-session-agents` -> `tddy-coding-agent-specs` |
| P352 | `tddy-telegram-control` -> `tddy-coding-agent-specs` |
| P364 | `tddy-tool-engine` -> `tddy-coding-agent-specs` |

Left out: **P246** (`tddy-session-activity` -> `tddy-coding-agent-specs`), to the follow-up node
**n55b session-activity-off-specs**. See Decisions.

## Boundaries

- Classes: `tddy-coding-agent-specs` and the four callers are deep modules. `tddy-coding-agent-specs/api` is an
  interface, `tddy-coding-agent-specs/files` a library, and the `whole/wiring-tests` parts are tests-only wiring.
- New edges, production: each of the four callers -> `tddy-coding-agent-specs/api`; `tddy-coding-agent-specs` -> its own
  api; `tddy-tool-engine` -> `tddy-coding-agent-specs/files`; `tddy-session-agents` -> `tddy-workflow`.
- New edges, tests: `tddy-coding-subagent` and `tddy-session-agents` -> `tddy-coding-agent-specs/files`,
  `tddy-session-agents` -> `tddy-actions/tools`, and the tests-only wiring parts of `tddy-coding-subagent` and
  `tddy-tool-engine` -> `tddy-coding-agent-specs`.
- It adds no edge from a deep module to the implementation of another. It adds no allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every spec YAML file, and what a launch renders.
- Size (production lines, `lines.py`): `tddy-coding-agent-specs` 3,544, of which about 1,000 move to the api;
  `tddy-coding-subagent` 1,513; `tddy-session-agents` 7,491; `tddy-telegram-control` 6,606; `tddy-tool-engine` 11,781,
  over the 10,000 limit and changed by two import lines. `tddy-agent-launch` 36,019 and `tddy-session-lifecycle` 19,871,
  also over it, change a few call sites each. Treatment: none here.

## Prerequisites

All landed: #1598 (n26), #1592 (n27) and #1583.

Open code issue in a file this node edits:
[oversized-file: pickers](../../../packages/tddy-telegram-control/docs/code-issues/oversized-file-telegram-session-control-pickers.md):
three expressions change, no lines added. Re-measure at wrap.

## Placement

**Streak:** `#flat-t4`, node 55
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/specs-api`
**Why standalone:** everything it needs is on master.

## Dependencies

Overlap with open PRs; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1612 (n63, ready) | `tddy-telegram-control`: `BUILD.bazel`, `Cargo.toml`, `docs/architecture.md`, `telegram_session_control/mod.rs`, `whole/wiring-tests/tests/telegram_start_agent_from_spec.rs`; `tddy-daemon/src/runtime/telegram_wiring.rs` |
| #1610 (n32, draft; planned edits) | `tddy-agent-launch/src/remote_agent_launch.rs`: one line here, import paths there; root `BUILD.bazel`, `Cargo.lock`, `crates.json`, `bazel/acceptance/daemon-kernel.txt` |
| #1611 (n39, draft; planned edits) | `Cargo.lock` |
| #1615 (n40, draft; planned edits) | root `BUILD.bazel`, `Cargo.lock`, `crates.json`; the `flat-api-actions-api.txt` and `flat-api-fs-entry-points.txt` lists |
| #1616 (n38, draft; planned edits) | root `BUILD.bazel`, `Cargo.lock`, `crates.json` |

**Land after #1612.** With the others the shared lines are lists. The operator's own change to the daemon, the
supervisor and the per-user service may meet this node in `runtime/telegram_wiring.rs`: one line here.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the four row files, so `guard_test` fails on exactly those edges until `/green`
cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1, once #1612 has landed.
**Greenable independently:** yes.
**Blocks:** n67, n74, n76, n80, n84 and the follow-up n55b.

Order: steps 1 and 2 first, with every crate of the table in step 2 building; then steps 3 to 6 in any order.

## Plan

### 1. `tddy-coding-agent-specs/api` (new, `tddy_rust_api`)

Deps: `//packages/tddy-actions/tools`, `//packages/tddy-agent-backend/api`, `//packages/tddy-usage/api`; crates `serde`,
`serde_json`, `thiserror-1.0.69`; `dev_crates` `pretty_assertions`, `serde_yaml`.

**The port**, `api/coding_agents.rs`. It has the four lookups the callers make and nothing else:

```rust
/// The coding agents a host declares, as the code that reads their specs sees them.
pub trait CodingAgents: Send + Sync {
    /// Every agent, ordered by id.
    fn all(&self) -> Vec<&CodingAgentSpec>;
    fn get(&self, id: &str) -> Option<&CodingAgentSpec>;
    /// The agent a session of `session_type` runs.
    fn for_session_type(&self, session_type: &str) -> Option<&CodingAgentSpec>;
    /// The session type agent `id` declares, when it declares one.
    fn session_type_of(&self, id: &str) -> Option<&str>;
}

/// No agents: every lookup is `None`, every gate refuses.
pub struct NoCodingAgents;
```

**The values**, moved with their derives, serde attributes and doc comments; signatures do not change:

| From `src/` | Items |
|---|---|
| `capability.rs` (whole) | `Capability` with `ALL`, `as_str`, `name`, `Display` |
| `spec.rs` | `CodingAgentSpec { id: String, run: RunSection, agent: CodingAgentSection }`, `CodingAgentSection`, `PeerNameSlot`, `DEFAULT_ANSWER_WAIT_SECS: u64` |
| `spec/slot_shapes.rs` (whole) | `McpSlot`, `McpFormat`, `ToolSlot` (`flag`), `SettingsPermissionsSlot`, `Unsupported`, `FlagSlot`, `OverlayInstructionsSlot`, `InstructionsSlot`, `HooksSlot` |
| `spec/argv.rs` | `CuratedModel` (`id`, `label`), `ModelsSection` |
| `spec/effort_slot.rs` | `EffortSlot`, `EffortCarry`, the private `EffortSlotShape` and its two conversions |
| `spec/headless_section.rs` (whole) | `HeadlessSection` (`protocol`, `run_section`), `HeadlessPermissionPolicy`, the private `PermissionPolicyYaml` |
| `spec/model_report_slot.rs` | `ModelReportSource` (`applies_to`, `accepts`) |
| `spec/route_slot.rs` | `RouteSlot`, `ResumeSlot`, `Placement` (`anywhere`, `as_str`, `Display`), `PlacementError` |
| `spec/turn_input_slot.rs` | `TurnInputSlot` |
| `spec/variant.rs` | `AgentVariant` |
| `spec/acp.rs` | `AcpSection` (`run_section`) |
| `spec/activity_slot.rs` | `ActivitySource` (`reads_hooks`, `reads_transcript`), `SpokenRole`, `HookMessageSource`, `ActivitySlot` (`is_default`, `followed_transcript`, `spoken_in_hook`), `TranscriptSource` (`map_line`, `render_path`), `TRANSCRIPT_PATH_VARIABLES`, `TranscriptPathVars`, `LineRule`, `EntryKind`, `EmitRule`, `TranscriptEntry`, `worktree_slug`, and their private helpers |
| `slots/conversation.rs` (whole) | `DEFAULT_CONVERSATION_MINT_DEADLINE_SECS`, `ConversationSlot` (`rotation`, `hook_reported`, `mint_deadline`), `RotationSlot` (`step`, `hooks`), `RotationHook` (`conversation_of`), `RotationState`, `RotationStep` |

Methods of `CodingAgentSpec` that move, because each only reads the value:

```rust
pub fn answer_wait_secs(&self) -> u64
pub fn capabilities(&self) -> &BTreeSet<Capability>
pub fn has(&self, capability: Capability) -> bool
pub fn route_support(&self) -> RouteSupport
pub fn conversation(&self) -> ConversationSlot
pub fn effort(&self) -> Option<&EffortSlot>
pub fn home_dirs(&self) -> &[String]
pub fn peer_name(&self) -> Option<&PeerNameSlot>
pub fn turn_input(&self) -> Option<&TurnInputSlot>
pub fn model_report(&self) -> &[ModelReportSource]
pub fn activity(&self) -> &ActivitySlot
pub fn product(&self) -> &str
pub fn headless(&self) -> Option<&HeadlessSection>
pub fn acp(&self) -> Option<&AcpSection>
pub fn acp_mcp(&self) -> Option<&McpSlot>
pub fn acp_tool_deny(&self) -> Option<&ToolSlot>
pub fn pass_env(&self) -> &[String]
pub fn require_placement(&self, placement: Placement) -> Result<(), PlacementError>
pub fn argv_params(&self) -> BTreeSet<String>
pub fn binds_argv_param(&self, param: &str) -> bool
pub fn curated_models(&self) -> (Vec<(String, String)>, String)
```

`RouteSupport`, `RouteShape`, `ProviderKind` and the headless protocol values are `tddy-agent-backend/api`'s already.
The tests of `activity_slot.rs` and `spec.rs`'s `tool_slot_tests` move with their types and run as `api-unit`.

### 2. `tddy-coding-agent-specs` (the module)

- `src/lib.rs` has `pub use tddy_coding_agent_specs_api::api;` and takes the moved names in its `pub use` lists from it,
  `slots::conversation` included. A caller outside this node keeps its imports.
- `impl CodingAgents for CodingAgentRegistry` in `registry.rs` delegates to its inherent methods, which stay.
- `terminal_keys.rs` moves whole to `tddy-coding-agent-specs/files`: `named_key_bytes(name: &str) -> Option<Vec<u8>>`,
  `is_key_name(name: &str) -> bool`. `validate_turn_input_slot` reads it there. No re-export: its one outside user is
  `tddy-tool-engine`.
- Stays: `CodingAgentRegistry` and its `OnceLock`, `RegistryError`, `CodingAgentExtension`, `SpecError`, every
  `validate_*`, `AgentEnvBase`, the session types, `headless.rs`, `claude_tools.rs`, all slot renderers, `routed_agent`,
  `package_runner`, `AcpCommandError`, `VariantError`, `HOST_AGENT_VARIANT` and the embedded-spec functions.

Seven methods parse or render, so they stay. A crate cannot add methods to another crate's type, so each becomes a
function with the same body:

```rust
pub fn coding_agent_spec_of(def: &ToolDef) -> Result<CodingAgentSpec, SpecError>          // was CodingAgentSpec::of
pub fn render_run_argv(spec: &CodingAgentSpec, binary: &Path, values: &[(&str, &str)], flags: &[&str])
    -> Result<Vec<String>, SpecError>
pub fn model_listing_argv(spec: &CodingAgentSpec, binary: &Path) -> Option<Result<(Vec<String>, String), SpecError>>
pub fn acp_command(spec: &CodingAgentSpec, tool: &ResolvedTool, package_runner: bool, route_args: Vec<String>)
    -> Result<AcpAgentCommand, AcpCommandError>
pub fn variant_args(spec: &CodingAgentSpec, name: &str) -> Result<Vec<String>, VariantError>
pub fn variant_hooks_args(spec: &CodingAgentSpec, name: &str, hooks_file: &Path) -> Result<Vec<String>, VariantError>
pub fn passed_env(spec: &CodingAgentSpec, parent: impl IntoIterator<Item = (OsString, OsString)>)
    -> Vec<(String, String)>
```

Every caller; all of them may name the module:

| Function | Production callers | Suites |
|---|---|---|
| `coding_agent_spec_of` | `tddy-agent-launch` `spec_launch.rs` (3); `tddy-coder` `headless_from_spec.rs`, `acp_from_spec.rs`; `tddy-sandbox-app` `agent_spec.rs` (2); `tddy-session-lifecycle` `coding_agent_launcher/acp.rs`; the module's `registry.rs`, `lib.rs` | `tddy-agent-launch`: `src/cli_route_launch_tests.rs`, `src/session_provider_route_tests.rs`, `tests/{remote_agent_launch,coder_agent_launch_on_path,spec_launch,host_launch_tools_guidance,target_trust}_acceptance.rs`, `tests/agent_env_allow_list.rs`, `tests/acme_target_support/mod.rs`; `tddy-session-lifecycle`: `tests/acp_agents_from_spec_acceptance.rs`; the module's own |
| `render_run_argv` | `tddy-agent-launch` `restore_tabs/{new_tab,new_target_tab}.rs`; `tddy-session-split` `svc_spawn_split_agent/launch.rs` | `tddy-session-lifecycle`: `tests/claude_cli_{session,permission_mode}_acceptance.rs`; the module's own |
| `model_listing_argv` | `tddy-tools-cli` `main.rs` | the module's own |
| `acp_command` | `tddy-coder` `acp_from_spec.rs`; `tddy-session-lifecycle` `coding_agent_launcher/acp.rs` | none |
| `variant_args`, `variant_hooks_args` | `tddy-session-split` `agent_argv.rs`; `tddy-sandbox-app` `host_agent.rs` (`variant_args`) | the module's own |
| `passed_env` | `tddy-agent-launch` `remote_agent_launch.rs`, `launch_manifest.rs`, `restore_tabs/new_target_tab.rs`, `cli_agent_steps/conversation.rs` | the module's own |

The module's own suites that change: `cursor_spec_acceptance`, `antigravity_spec_acceptance`, `muse_spec_acceptance`,
`agent_env_base_load`, `harness_specs_acceptance`, `host_agent_variant`, `route_inline_config_load`, `pass_env_schema`,
`spec_effort`, `spec_load_acceptance`, `usage_section_acceptance`, and `headless_protocol_spec_unit` in
`whole/wiring-tests`. Call form only; no assertion changes.

### 3. `tddy-coding-subagent` (P88)

```rust
pub fn coding_agent_defs_from(registry: &dyn CodingAgents, profiles: &[HarnessProfile],
    allowed_agent_ids: &[(String, Option<String>)]) -> Vec<CodingAgentDef>
pub fn confinable_acp_agents(registry: &dyn CodingAgents) -> Vec<String>
pub fn refuse_unless_registry_confinable(registry: &dyn CodingAgents, harness: &str, managed: bool) -> Result<(), String>
```

- `confinement_of_spec`, `refuse_unless_spec_confinable`, `transport_of_spec`, `permission_policy_of_spec` and
  `transport_and_policy_wire_of_spec` change import paths only (`CodingAgentSpec`, `ToolSlot`,
  `HeadlessPermissionPolicy`).
- **Deleted**: `coding_agent_defs`, `transport_of`, `permission_policy_of`, `transport_and_policy_wire`. They read
  `CodingAgentRegistry::builtin_cached()`, and no production code calls them. Their suites call the forms above over
  the built-in registry, with the same assertions.
- Outside callers pass a `&CodingAgentRegistry`, which coerces, so they do not change: `tddy-session-lifecycle`
  `coding_agent_launcher/{acp,headless}.rs`, `tddy-daemon-rpc` `catalog/subagent_row.rs`.

### 4. `tddy-session-agents` (P258)

| File | Change |
|---|---|
| `coding_agent.rs` | `&dyn CodingAgents` in `coding_agent_defs_for`, `refuse_unconfinable_harness`, `refuse_in_managed_session`, `start_coding_agent_session`, `harness_transport`, `acp_usage_tap`, `start_acp_session`, `coding_agent_defs_from`; `&*self.coding_agents` at the five uses in `impl AgentRoster` |
| `usage_registration.rs` | `&dyn CodingAgents` in `accounted_binding` |
| `agent_host_callbacks.rs` | `AgentRoster.coding_agents: Arc<dyn CodingAgents>` |
| `session_agent_roster.rs` | the store's field and `SessionAgentRosterStore::new` take `Arc<dyn CodingAgents>`; `SnapshotSources.coding_agents: &'a dyn CodingAgents` |
| `agent_roster.rs`, `svc_provision_agent_clone.rs` | `NO_AGENT_SESSION_TYPE` from `tddy-workflow`, which owns it |

- `CodingAgentRegistry::empty()` becomes `NoCodingAgents` in `clone_host_precheck_tests.rs`, in two tests of
  `session_agent_roster.rs`, and in the suites `clone_placement_reattach_acceptance`,
  `remote_answer_forward_acceptance`, `agent_conversation_system_prompt` and `conversation_transcript_record`. The
  roster's `sources` test helper, which took the built-ins, does too: no record in those tests names a harness.
- The three tests in `usage_registration.rs` stay, because what they call is `pub(crate)`. They take one agent, `claude`,
  read from the `files` library's YAML with `serde_yaml`, behind a test double of the port.
- Outside: `tddy-session-lifecycle` `svc_session_agent_port_adapters.rs` passes `&*self.roster.coding_agents`. Its
  `handler_state.rs`, `svc_coding_agents_wiring.rs` and `svc_host_builders/stores.rs`, and `tddy-session-split`'s
  `split_room_hosting_port`, hand over an `Arc<CodingAgentRegistry>` by value, which coerces.

### 5. `tddy-telegram-control` (P352)

- `telegram_session_control/mod.rs`: the field and `with_coding_agents` take `Arc<dyn CodingAgents>`; the default is
  `NoCodingAgents`, which answers what `CodingAgentRegistry::empty()` answered.
- `agent_choices.rs`: `TelegramAgentChoices::of(registry: &dyn CodingAgents) -> Self`; `Capability` and
  `CodingAgentSpec` by their api paths.
- `pickers.rs` (2) and `session_start.rs` pass `&*self.coding_agents`; the return type in `pickers.rs` takes its api path.
  `cli_spawns.rs` does not change.
- Outside: `tddy-daemon` `runtime/telegram_wiring.rs` and one line of the wiring suite `telegram_start_agent_from_spec`
  hand over `x.clone()` in place of `Arc::clone(&x)`, which does not coerce.
- `tests/support/session_ports.rs` is deleted. No suite of `tests/` includes it, so it is not compiled; the suites that
  use it have their copy in `whole/wiring-tests/tests/support/`.

### 6. `tddy-tool-engine` (P364)

- `terminal_keys.rs`: `named_key_bytes` from `tddy-coding-agent-specs/files`.
- `delivery_route.rs`: `CodingAgentSpec` from the api; it reads only `peer_name()`. `tddy-daemon-rpc`
  `exec_tool/project_home/port.rs`, which builds `DeliveryInputs`, does not change: it is the same type.

### 7. Suites that move

| Suite | Goes to | Why |
|---|---|---|
| `tddy-coding-subagent/tests/{catalog_acceptance,transports_acceptance,registry_driven_agents}.rs` (whole) | `tddy-coding-subagent/whole/wiring-tests` | run over the real registry, one of them with files in `<tddyhome>/tools` |
| `a_harness_outside_the_subagent_set_has_empty_wire_fields`, in `src/transports.rs` | `transports_acceptance.rs` there | reads the built-in registry |
| `tddy-telegram-control/tests/telegram_agent_choices_unit.rs` (whole) | `tddy-telegram-control/whole/wiring-tests` | loads the registry from files |
| the four tests of `tddy-tool-engine/src/delivery_route.rs` that name a shipped agent | `tddy-tool-engine/whole/wiring-tests`, `delivery_route_of_shipped_agents.rs` | read the shipped specs |

`tddy-coding-subagent/tests/spec_confinement_unit.rs` stays: it builds its specs from YAML text, so only its import
paths change. `delivery_route.rs` keeps its no-agent test. No assertion changes.

### 8. Manifests, lists and docs

- `BUILD.bazel`: `has_api = True` on `tddy-coding-agent-specs`; the callers' labels become the api. `Cargo.toml` of the
  callers keeps the package, because an api has no Cargo package.
- `tddy-tool-engine` and the test dependencies of two crates gain `tddy-coding-agent-specs-files`; the wiring parts of
  `tddy-coding-subagent` and `tddy-tool-engine` gain `tddy-coding-agent-specs`; `Cargo.lock`. `serde_yaml` is in the
  workspace already. Test dependencies whose last suite moved are removed.
- The root `BUILD.bazel` list gains `tddy-coding-agent-specs/api`. `crates.json`: the note of the `files` library.
- `bazel/acceptance/`: the labels of the four suites that move whole, in `daemon-kernel.txt`, `telegram-control.txt`,
  `flat-api-actions-api.txt`, `flat-api-fs-entry-points.txt`, `flat-api-service-interface.txt` and
  `flat-deps-fs-workflow-recipes.txt`.
- At wrap: `tddy-coding-agent-specs` README, `files/README.md` and `docs/coding-agent-specs.md` (key names, method
  names), `tddy-coding-subagent/docs/architecture.md`, `tddy-tool-engine/docs/terminal-typing.md`,
  `tddy-session-agents/docs/session-agent-roster.md`, `tddy-telegram-control/docs/architecture.md`, and
  `docs/ft/daemon/telegram-session-control.md` (the path of the suite that moves).

## Decisions

- **Split: P246 is not cut here.** The four rows already change well over a hundred files, most of them by an import or a
  call form. `tddy-session-activity` adds the largest single caller: the tests of `session_list_enrichment.rs`, three
  suites, and an `Option<&CodingAgentRegistry>` in functions that `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-session-split`,
  `tddy-daemon-rpc`, `tddy-daemon` and `tddy-desktop` call. Follow-up **n55b session-activity-off-specs** (P246, needs n55).
  The api here already has every value and all four lookups it needs.
- **An api with the values, and a port for the registry.** Rejected: the specs as a library, as #1592 did with
  `ToolRegistry`. A library may not depend on an interface, and the section holds values of `tddy-usage/api` and
  `tddy-agent-backend/api`. Rejected: reclassifying the crate. It renders launches, which is domain behaviour.
- **The whole `CodingAgentSection` moves, not only the fields these callers read.** A second, smaller spec type would need
  a conversion, and each later caller would widen it.
- **Methods that read the value move; methods that parse or render stay as functions.** The guide allows an interface the
  methods of its own values. `map_line` and `step` are such methods: they compute from the value and their arguments, keep
  nothing and do no I/O. Rejected: an extension trait that keeps the method syntax. It hides which crate a call needs.
- **`NoCodingAgents` keeps an existing default.** Telegram's harness starts with no agents today, and says so. Rejected: a
  required constructor argument, which changes a contract this refactor should not.
- **The key-name table goes to the `files` library.** It is a pure table two crates read. Rejected: the api, since the
  table is not a spec value; and `tddy-task/terminal`, which would bring `avt` and `tokio` into every user of the specs.
- **Four `builtin_cached()` helpers of `tddy-coding-subagent` are deleted.** Only tests called them. Behind the port they
  would need a registry of their own.
- **Contract self-review:** every use of `tddy_coding_agent_specs` in `src`, `tests` and `whole` of the four callers was
  listed by grep, and each has a line in steps 3 to 7. All of them are values, one of the four lookups, `empty()`,
  `NO_AGENT_SESSION_TYPE`, the key table, or a test over the shipped specs. No row cascades: the api's three dependencies
  are a library and two interfaces.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P88`, `P258`, `P352` and `P364`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
