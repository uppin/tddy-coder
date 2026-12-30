# flat-t4 UA: tddy-usage's callers behind its api, a records library and a port (#flat-t4 26)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `packages/tddy-usage/api` exists since #1583, with `FieldEq` and `FieldPath`. It gains the rest of the binding model, `UsageContext`, `ConversationRecord` and one port, `UsageAccounting`.
- New library part `packages/tddy-usage/records` (`tddy-usage-records`): the codecs of the two files a session keeps, `usage-context.json` and `usage-conversations.jsonl`, over the `Fs` port they are handed.
- `tddy-usage` keeps the evaluation (globbing, JSONL folding, SQLite) and implements the port. `tddy-daemon` injects it.

## Rows cut

P581 `tddy-agent-backend`, P583 `tddy-agent-launch`, P585 `tddy-coding-agent-specs`, P586 `tddy-coding-subagent`, P592 `tddy-session-activity`, P593 `tddy-session-agents`, P595 `tddy-spawn`, T73 `tddy-session-lifecycle`, each -> `tddy-usage`.

**Left out:** none.

## Boundaries

- Classes: `tddy-usage` and the eight callers are deep modules; `tddy-sandbox-app` and `tddy-daemon` are wiring. New rows in `crates.json`: `tddy-usage-records` (`library`), `tddy-session-agents-whole-wiring-tests` (`wiring_tests_only`), and `tddy-session-activity-whole-wiring-tests` unless #1593 brought it.
- New edges: callers -> `tddy-usage/api` and `tddy-usage/records`; `tddy-discovery` -> `tddy-usage/api`; `tddy-usage` -> `tddy-usage/records`; `tddy-daemon` -> `tddy-usage`. The api takes `log` beside `serde` and `serde_json`, all in `tddy-usage`'s manifest. The part takes `tddy-fs/contract`, `serde`, `serde_json`, `log`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate.
- Size (`lines.py`, production): `tddy-usage` 1,538 and its api 50; about 450 lines move to the api and 100 to the part. Over the limit already: `tddy-agent-launch` 35,978, `tddy-session-lifecycle` 19,724, `tddy-session-activity` 11,215. Each gets path changes and at most about 40 lines. Treatment: none.
- Each caller's `Cargo.toml` drops `tddy-usage`, and those that use the part gain `tddy-usage-records`; `Cargo.lock` follows through `//:crates_repin`.

## Placement

**Streak:** `#flat-t4` — node 26
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/usage-api`
**Why standalone:** its one need, #1583, is on master.

## Dependencies

No behaviour need on an open node. Shared files:

| PR | Shared files | Order |
|---|---|---|
| #1590 (n25) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`; `crates.json` | neighbouring lines; **this node lands second** |
| #1594 (n31) | root `BUILD.bazel`, `Cargo.lock`; `tddy-session-activity/{BUILD.bazel,Cargo.toml}` | the same. It edits `svc_host_builders/stores.rs`, this node its parent file |
| #1582 (n17) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`; `crates.json`; `BUILD.bazel` of `tddy-agent-launch`, `tddy-session-activity`, `tddy-session-agents`, `tddy-session-lifecycle`, `tddy-daemon`; `tddy-session-lifecycle/Cargo.toml`, `tddy-daemon/Cargo.toml`; `tddy-session-agents` `clone_host_precheck_tests.rs`; `tddy-session-split/tests/split_room_hosting_port.rs`; `tddy-daemon` `mount_host.rs` | the same. The three `.rs` files each gain one line here |
| #1593 (n28, draft) | **The real overlap.** It moves `session_usage_stream_acceptance.rs` and `model_report_record.rs` to a new `tddy-session-activity/whole/wiring-tests`, where this node needs them too. Also `service.rs`, `service/{ports,rpc}.rs`, `svc_activity_ports.rs`, `handler_state.rs`, `mount_host.rs`, `jail_launch.rs` | **this node should land second**, and then only edits the two suites in place. If it lands first, it creates the part and #1593 adds its suites |
| #1592 (n27, draft) | `tddy-coding-agent-specs` `spec.rs`, `spec/{acp,headless_section}.rs`, `usage_section_acceptance.rs`; `tddy-agent-launch` `spec_launch.rs`, `tab_jail_agent/tests.rs`; `svc_host_builders.rs`, `mount_host.rs`, `split_room_hosting_port.rs`; the manifests of `tddy-coding-subagent` and `tools-cli-tests` | paths on neighbouring lines; whoever lands second rebases |
| #1596 (n30, draft) | manifests of `tddy-spawn` and `tddy-session-lifecycle`; root manifests | whoever lands second rebases |
| #1595 (n58, draft) | none by its plan | |

Needed by: n55 (the spec holds `UsageSection`), n61 (`ConversationRecord`).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the eight row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n55, n61

## Plan

### 1. `tddy-usage/api`

| Module | Items, as they are today | From |
|---|---|---|
| `section` | `UsageSection`, `UsageSource`, `JsonlSource`, `SqliteSource`, `RootMatch`, `IdentitySpec`, `ChildrenBy`, `MainMatch`, `MainSpec`, `ChildrenSpec`, `NameSpec`, `RecordSpec`, `Aggregate`, `CounterMap`; fields, derives and serde attributes unchanged | `src/section.rs`, with its unit tests |
| `section` | `UsageSection::validate(&self) -> Result<(), String>`, today `validate_usage_section(section: &UsageSection) -> Result<(), String>`; its private checks and `is_identifier` come along | `src/section.rs`, `src/sqlite.rs` |
| `section` | `SqliteSource::named_identifiers(&self) -> Vec<(&'static str, &str)>`, today a function; `src/sqlite.rs` still reads it to build its queries | `src/sqlite.rs` |
| `section` | `pub const MAIN_VARIABLES: &[&str]`, `pub const FILE_VARIABLES: &[&str]` | `src/tree.rs` |
| `counter_expr` | `CounterExpr`: `evaluate(&self, line: &serde_json::Value) -> Option<u64>`, `paths(&self) -> impl Iterator<Item = &FieldPath>`, `as_str(&self) -> &str` | `src/counter_expr.rs`, with its unit tests |
| `template` | `PathTemplate`: `new(text: impl Into<String>) -> Self`, `as_str(&self) -> &str`, `variables(&self) -> Vec<&str>`, `render(&self, allowed: &[&str], lookup: &dyn Fn(&str) -> Option<String>) -> Result<String, TemplateError>`; `enum TemplateError { UnknownVariable { template: String, variable: String }, Unset { template: String, variable: String } }` | `src/template.rs`, with its unit tests |
| `context` | `UsageContext { agent_home: Option<PathBuf>, session_dir: PathBuf, conversation_id: Option<String>, worktree: Option<PathBuf>, agent_label: String, fallback_model: String }` | `src/gather.rs` |
| `record` | `ConversationRecord` with `new(agent: impl Into<String>, id: impl Into<String>, model: impl Into<String>, input_tokens: u64, output_tokens: u64, turns: u32) -> Self` | `src/token_accounting.rs` |
| `accounting` | the port, below | new |

```rust
/// Evaluates agents' usage bindings over the files the agents write.
pub trait UsageAccounting: std::fmt::Debug + Send + Sync {
    /// Every conversation `section` yields for the session `ctx` describes, the main one first.
    fn account(&self, section: &UsageSection, ctx: &UsageContext) -> Vec<ConversationRecord>;

    /// The session's usage snapshot from the context its launch recorded, `binding_for` giving the
    /// binding of a spec id. A session with no context reports only its tddy subagents.
    fn session_usage(
        &self,
        session_dir: &Path,
        binding_for: &dyn Fn(&str) -> Option<UsageSection>,
    ) -> Vec<ConversationRecord>;
}
```

### 2. The library part `tddy-usage/records`

Two modules, moved with their unit tests. Signatures unchanged:

```rust
pub const USAGE_CONTEXT_FILE: &str = "usage-context.json";
pub struct UsageContextFile { pub spec_id: String, pub agent_home: Option<PathBuf>, pub conversation_id: Option<String>, pub worktree: Option<PathBuf>, pub model: Option<String> }
pub fn write_usage_context_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, context: &UsageContextFile) -> std::io::Result<()>;
pub fn read_usage_context_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Option<UsageContextFile>;

pub const CONVERSATION_REGISTRY_FILE: &str = "usage-conversations.jsonl";
pub struct RegisteredConversation { pub spec_id: String, pub conversation_id: String, pub agent_home: Option<PathBuf>, pub worktree: Option<PathBuf>, pub parent_id: String, pub agent_label: String }
pub fn register_conversation_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, conversation: &RegisteredConversation) -> std::io::Result<()>;
pub fn registered_conversations_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Vec<RegisteredConversation>;
```

Registration: root `Cargo.toml` members, root `BUILD.bazel` (package list and cargo files), `crates.json`. It gets a `README.md` and its own copy of `tests/fs_port.rs`.

### 3. `tddy-usage`

- Re-exports its own `api`, as the guide asks. It does not re-export `records`: callers name the part.
- New `src/file_usage.rs`: `pub struct FileUsage { fs: Arc<dyn Fs> }`, `FileUsage::new(fs: Arc<dyn Fs>) -> Self`, implements the port over `account_on` and `gather_session_usage_for_on`. Those two and `gather_session_usage_on`, `merge_sources` keep their signatures, so `tddy-sandbox-app` needs no edit.
- `token_accounting` keeps `TokenUsage` and `format_token_summary`; `ConversationRecord` leaves it.
- Tests: import paths in `gather_acceptance.rs`, `registry_acceptance.rs`, `token_summary_acceptance.rs` and `support/mod.rs`. `no_agent_vocabulary.rs` scans `api/` and `records/src/` beside `src/`, so the moved code stays covered.

### 4. Every use the callers make

| Row | Use | Goes to |
|---|---|---|
| P581 | `src/token_accounting.rs`, a glob re-export of `tddy_usage::token_accounting` | the module goes. `tddy_core::token_accounting::ConversationRecord`, four uses in `tddy-discovery/src/subagent_runtime.rs` (a doc link too), becomes the api's. P172 stays: that crate uses more of `tddy-core` |
| P581 | `tests/token_accounting_red.rs` (`TokenUsage`) | moves to `tddy-usage/tests/` |
| P581 | `tests/headless_driver_acceptance.rs` `FieldEq` | api |
| P583 | `src/usage_context.rs` `write_usage_context_on`, `UsageContextFile`; `src/transcript_follower.rs` `read_usage_context_on` | records |
| P583 | `src/spec_launch.rs` `UsageSection`, returned by `usage_bindings` | api |
| P583 | `src/tab_jail_agent/tests.rs` `write_usage_context_on`, `UsageContextFile`, `USAGE_CONTEXT_FILE`; `tests/transcript_follower_acceptance.rs` the first two | records |
| P585 | `src/spec.rs` `UsageSection`, `validate_usage_section` | api, `usage.validate()` |
| P585 | `src/spec/activity_slot.rs` `FieldEq`, `FieldPath`, `PathTemplate`, `TemplateError`; `src/spec/{acp,headless_section}.rs` `FieldEq` | api |
| P585 | `tests/usage_section_acceptance.rs` `UsageSource`, `CounterMap`, `Aggregate` | api |
| P586 | `src/session.rs` `UsageSection`, `UsageContext`, `account_on` | api; `UsageReading.fs: Arc<dyn Fs>` becomes `usage: Arc<dyn UsageAccounting>` |
| P586 | `src/session/subagent_session.rs`, two unit tests that read a tapped file | § 6 |
| P592 | `src/service/ports.rs` `UsageSection` in `UsageBindings` | api |
| P592 | `src/service/usage_pollers.rs` `gather_session_usage_for_on`, `ConversationRecord` | `session_usage` of the port; api. `stream` and `join` take `&Arc<dyn UsageAccounting>` where they took the filesystem |
| P592 | `src/service/model_report.rs` `read_usage_context_on`; `UsageContext`; `account_on` | records; api; the port |
| P592 | `tests/model_report_record.rs`, `tests/session_usage_stream_acceptance.rs` | § 6 |
| P593 | `src/coding_agent.rs` `read_usage_context_on`, `RegisteredConversation`, `register_conversation_on`; `UsageContext` | records; api |
| P593 | its unit tests: `write_usage_context_on`, `UsageContextFile`, `registered_conversations_on`; `gather_session_usage_for_on` | records; § 6 |
| P593 | `tests/headless_coding_agent_opens_as_a_headless_conversation.rs`, one test | § 6 |
| P595 | `src/spawner.rs` `write_usage_context_on`, `UsageContextFile`; `tests/usage_context_spawn.rs` `read_usage_context_on`, `UsageContextFile` | records |
| T73 | `tests/usage_context_acceptance.rs` `read_usage_context_on`, `USAGE_CONTEXT_FILE`; `tests/sandbox_tab_support/mod.rs` `write_usage_context_on`, `UsageContextFile`, `USAGE_CONTEXT_FILE` | records |

### 5. Injection

`tddy-daemon` (`mount_host.rs`, in the builder chain) -> `DaemonSessionHost::with_usage_accounting(Arc<dyn UsageAccounting>)` -> `HostInstalls.usage: Option<…>` -> the two services below. Every program that serves a session host builds this runtime.

- `ActivityServiceImpl::with_usage_accounting(Arc<dyn UsageAccounting>)`, a builder beside `with_agents`; `svc_activity_ports.rs` calls it. Without one, `StreamSessionUsage` answers `FAILED_PRECONDITION` naming the missing accounting. A hook report whose `usage` source applies fails the same way, once the session has a context and its spec a binding; `reported_model` and `transcript_model` return a `Result` for it.
- `AgentRoster.usage: Option<Arc<dyn UsageAccounting>>`, beside `coding_agent_launcher`. Three constructors: `handler_state.rs`, `clone_host_precheck_tests.rs`, `tddy-session-split/tests/split_room_hosting_port.rs`.
- `register_usage_conversation` has seven parameters, so it is split. Before the agent starts, a check reads the binding and the main conversation; when both are there and no accounting is installed, the open is refused with `FAILED_PRECONDITION`, and no agent runs. After the start, registration takes what the check found.

### 6. Tests that need the real evaluator

| Test | Goes to |
|---|---|
| `tddy-session-activity` `session_usage_stream_acceptance.rs`, `model_report_record.rs`, whole | `tddy-session-activity/whole/wiring-tests` (see Dependencies, #1593) |
| `tddy-session-agents` `a_coding_subagent_the_daemon_opens_reports_its_own_usage_nested_under_the_session` | new `tddy-session-agents/whole/wiring-tests`; the fake CLI it shares becomes a support module both include, with `#[path]` |
| `tddy-session-agents`, unit test `a_registered_subagent_is_nested_under_…_with_its_tapped_cost` | stays, and asserts the registered line and the attached reading. The cost is asserted by the test above |
| `tddy-coding-subagent`, unit tests `cumulative_usage_reads_the_tapped_totals` and `a_conversation_that_has_tapped_nothing_yet_reports_zero` | the existing `tddy-coding-subagent/whole/wiring-tests`; all they name is public |
| `tddy-session-lifecycle/tests/terminal_session_usage_acceptance.rs`. It names no `tddy_usage` item, but streams usage from a session host | the existing `tddy-session-lifecycle/whole/tools-cli-tests`, which already includes the `agent_registry_support` it needs |

New tests, over in-file doubles: `UsageReading::totals` picks the conversation's own row; the usage stream and the hook report without accounting name what is missing; an open the session would account is refused before its agent starts. The three poller unit tests take a double that yields nothing.

### 7. Gates

Guard; `-Dwarnings` builds and tests of `tddy-usage`, its api and `records`, the eight callers, `tddy-discovery`, and the four tests-only parts. `tddy-session-lifecycle` in batches: `-unit`, `usage_context_acceptance`, the suites that include `sandbox_tab_support`. Builds of `tddy-daemon`, `tddy-sandbox-app`, `tddy-session-split` and its `split_room_hosting_port`. `tddy-sandbox-app`'s use of `tddy_usage` is macOS-only, so a Linux build does not check it.

## Decisions

- **The binding model is api values, not a library part** (the fork in the node map). `FieldEq` and `FieldPath` are there already. The rest is serde data whose methods answer from their own fields, which the guide allows. A library would have to take those two back, since it may not depend on an interface.
- **The context and registry files are a library, not a `UsageContextStore` port** (the node map's proposal). They are codecs of two file formats, used by five modules and the tests of a sixth, with all I/O through the `Fs` port they are handed: the shape of `tddy-changeset-format` and `tddy-daemon-kernel-config`. A port would add an injected object to every launch, resume and workflow spawn, only to forward to the `Fs` those callers already hold.
- **The evaluation is a port.** It globs the disk and opens SQLite, and only two callers need it.
- **The adapter holds the filesystem**, so the port has no `Fs` parameter. The wiring gives it the one the host uses.
- **A missing accounting is an error only where usage would be read.** `None` with an empty snapshot would look like a session that spent nothing. A required field in `ActivityPorts` would edit 13 suites, 11 of which never read usage. No suite that opens a coding agent on a host records a usage context, so the refusal reaches none of them.
- **`model_report_record.rs` moves whole**, though six of its eight tests need no evaluator: they share one 150-line fixture, and #1593 moves the file whole as well.
- **`TokenUsage` is moved, not deleted.** Only its own test reads it. Deleting it is outside a dependency cut.
- **`LOCKED_ROWS` is not edited**; the allowlist README says a cut deletes only the row's file.
- **Contract self-review:** the eight deleted files are the eight rows of `Rows cut`. § 4 comes from a grep of `tddy_usage` over each caller's `src`, `api` and `tests`, and every hit that is not a comment is in it. A second grep, for `token_accounting` and `StreamSessionUsage`, found the uses that do not name the crate: `tddy-discovery` and `terminal_session_usage_acceptance.rs`. The guard result is in the PR.

## Risks

- #1593 is being implemented and edits the same service files. Starting `/green` after it lands avoids doing the suite moves twice.
- `StreamSessionUsage` now depends on one line of daemon wiring. The moved lifecycle suite installs its own accounting, so it does not prove that line; a `tddy-daemon` runtime test should open the stream.
- The accounting check reads the usage context before the agent starts, where today it is read after. The context is written by the session's launch, so the answer differs only if the session is relaunched in between.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
