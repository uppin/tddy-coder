# Flat t4: an `:api` for `tddy-lsp`, `tddy-code-analysis` and `tddy-lsp-executor`

**Type**: Refactor
**Complexity**: 4/5

## Responsibility

Three callers stop linking an implementation they reach only through values and a few calls:

- `tddy-lsp-executor` reaches the LSP registry through a new port in the new `tddy-lsp/api`: `LspServers` and `LspQueries`.
  The daemon and the sandbox app (both wiring) build the `LspRegistry` and inject it.
- `tddy-index-daemon` runs coverage, reports, duplicate detection and complexity through a new port in the new
  `tddy-code-analysis/api`: `CodeAnalysis`. `tddy-index-daemon/whole` builds the implementation.
- `tddy-tools` reads the LSP tool catalog from the new `tddy-lsp-executor/api`.

The apis hold values, errors, constants and port traits. The registry, the JSON-RPC client, the capture, the reports and
the scoring stay in their crates.

## Rows cut

P208 `tddy-lsp-executor -> tddy-lsp`, P196 `tddy-index-daemon -> tddy-code-analysis`,
P376 `tddy-tools -> tddy-lsp-executor`.

Restored (see Decisions): P67, P197, P199, P372, P410, P411, T21.

## Boundaries

- No change to behaviour, wire format, file format or runtime. Old public paths stay as re-exports.
- Out of scope: P206/P207 (lsp-executor -> core / index-daemon), P198, P201, P478, P479, T11, P125, P139, and the other
  `tddy-tools` rows (AB1, SB2, C3).
- Sizes on master, production/tests: `tddy-lsp` 2025/3384, `tddy-lsp-executor` 1041/2042, `tddy-code-analysis` 2436/1700,
  `tddy-index-daemon` 3842/6521, `tddy-tools` 7155/8183. Each is smaller or about the same afterwards, and each new api is
  under 600 lines. No size treatment applies.

## Dependencies

None. T1 (#1540) edits the same `CodeIndexPorts { .. }` blocks in `tddy-index-daemon/tests`, on different lines. Whichever
PR lands second rebases.

## Plan

Paths are under `packages/`. Signatures are copied from master `3a74e1348`. When a module's items move, the module keeps
its file as a `pub use tddy_<crate>_api::api::<module>::*;` (or a list of the named items). Crate-internal `use crate::…`
paths and outside paths stay valid.

### 1. `tddy-lsp/api` (new; crate `tddy_lsp_api`, path `tddy_lsp_api::api`)

`api/BUILD.bazel`:
`tddy_rust_api(crate_name = "tddy_lsp", crates = ["serde_json", "thiserror-1.0.69"], proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-fs/contract:tddy-fs-contract"])`.

- `api/lib.rs`: `#[path = "mod.rs"] pub mod api;`.
- The crate `BUILD.bazel`: `has_api = True`.
- `src/lib.rs`: `pub use tddy_lsp_api::api;`.
- Add `"tddy-lsp/api"` to root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`.

The modules of the api:

- `api/allowlist.rs` is `src/allowlist.rs` moved whole:
  - `pub struct LanguageId(Cow<'static, str>)` (`:19`) with `RUST` (`:23`), `new(id: &str) -> Self` (`:26`),
    `as_str(&self) -> &str` (`:31`) and `Display` (`:36`);
  - `pub struct LaunchSpec` (`:44`) with `new` and its `with_*` builders (`:82–:123`);
  - `pub struct LspAllowList` (`:129`) with `new`, `allow`, `is_allowed`, `launch_spec` and `rust_only` (`:135–:161`);
  - `pub fn rust_analyzer_settings() -> Value` (`:179`) and
    `pub fn language_for_target_type(type_name: &str) -> Option<LanguageId>` (`:186`);
  - the tests (`:194–:261`).

  Its `use crate::root_settings::RootSettings` (`:11`) becomes `use crate::api::root_settings::RootSettings`.
- `api/error.rs`: `pub enum LspError` (`src/error.rs:5`), moved whole.
- `api/root_settings.rs`: `pub trait RootSettingsSource` (`src/root_settings.rs:26`), and `pub struct RootSettings` (`:48`)
  with `new` (`:52`), `Debug`, `PartialEq` and `Eq` (`:57–:69`). The tuple field is widened to `pub`, giving
  `pub struct RootSettings(pub Arc<dyn RootSettingsSource>);`, so that `src/root_settings.rs` can still match `RootSettings(source)`.
- `api/types.rs`: `src/client/types.rs` moved whole. It holds `Position` (`:8`), `Position::at(line: u32, character: u32) -> Self` (`:15`),
  `Range` (`:22`), `Location` (`:29`), `Diagnostic` (`:36`), `SymbolInfo` (`:46`) and `ResponseError` (`:56`).
- `api/workspace.rs`, from `src/registry.rs`:
  - `pub struct LspKey { pub root: PathBuf, pub language: LanguageId }` (`:38`) and `pub struct DocumentSource` (`:51`);
  - `pub fn workspace_root_for_on(fs: &dyn tddy_fs_contract::Fs, target_dir: &Path) -> Result<PathBuf, LspError>` (`:352`);
  - `pub fn workspace_root_within_on(fs: &dyn tddy_fs_contract::Fs, target_dir: &Path, bound: &Path) -> Result<PathBuf, LspError>` (`:371`);
  - the private helpers `nearest_workspace_root` (`:387`) and `declares_workspace` (`:417`).
- `api/servers.rs` holds the new ports, both `#[async_trait::async_trait]` and `Send + Sync`.
  - `pub trait LspQueries` replaces the inherent `LspClient` queries in `src/client/queries.rs`. Its signatures are unchanged:
    - `diagnostics(&self, uri: &str) -> Result<Vec<Diagnostic>, LspError>` (`:13`)
    - `workspace_diagnostics(&self) -> Result<Vec<(String, Vec<Diagnostic>)>, LspError>` (`:37`)
    - `definition(&self, uri: &str, pos: Position) -> Result<Vec<Location>, LspError>` (`:56`)
    - `references(&self, uri: &str, pos: Position) -> Result<Vec<Location>, LspError>` (`:64`)
    - `hover(&self, uri: &str, pos: Position) -> Result<Option<String>, LspError>` (`:72`)
    - `symbols(&self, uri: &str) -> Result<Vec<SymbolInfo>, LspError>` (`:83`)
    - `workspace_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>, LspError>` (`:118`)
  - `pub trait LspServers`:
    - `async fn get_or_spawn(&self, key: LspKey) -> Result<Arc<dyn LspQueries>, LspError>` replaces
      `LspRegistry::get_or_spawn(&self, key: LspKey) -> Result<Arc<LspService>, LspError>` (`src/registry.rs:110`).
    - `async fn bind_target(&self, key: LspKey, srcs: &[DocumentSource]) -> Result<Arc<dyn LspQueries>, LspError>` replaces
      `LspRegistry::bind_target(&self, key: LspKey, srcs: &[DocumentSource]) -> Result<Arc<LspService>, LspError>` (`:249`).
- `api/mod.rs` declares the six modules. It also has `pub use` lines for every item above:
  - `pub use allowlist::{language_for_target_type, rust_analyzer_settings, LanguageId, LaunchSpec, LspAllowList};`
  - `pub use error::LspError;`
  - `pub use root_settings::{RootSettings, RootSettingsSource};`
  - `pub use servers::{LspQueries, LspServers};`
  - `pub use types::{Diagnostic, Location, Position, Range, ResponseError, SymbolInfo};`
  - `pub use workspace::{workspace_root_for_on, workspace_root_within_on, DocumentSource, LspKey};`

`tddy-lsp/src`:

- `allowlist.rs`, `error.rs` and `client/types.rs` become re-exports from `tddy_lsp_api::api`.
- `root_settings.rs` re-exports `RootSettings` and `RootSettingsSource`.
- `impl LaunchSpec { pub(crate) async fn settled_at(mut self, root: &Path, observer: Option<&dyn SpawnObserver>) -> Result<Self, LspError> }`
  (`:71–:104`) becomes a free function with the same body:
  `pub(crate) async fn settled_at(mut spec: LaunchSpec, root: &Path, observer: Option<&dyn SpawnObserver>) -> Result<LaunchSpec, LspError>`.
  A crate cannot add methods to a foreign type. Its callers `registry.rs:184` and `root_settings.rs:289, :309, :339`
  become `settled_at(x, root, obs)`.
- `registry.rs` re-exports the `workspace.rs` items and keeps `LspRegistry`, `LspService` and `srcs_to_document_sources_on`.
- Add `impl LspQueries for LspClient`. Each method calls `LspClient::<same name>(self, …).await`.
- Add `impl LspServers for LspRegistry`. Each method calls the inherent method and maps the result with
  `Arc::clone(&service.client) as Arc<dyn LspQueries>`.
- `src/lib.rs:20–33` keeps its list and adds `pub use tddy_lsp_api::api::{LspQueries, LspServers};`.

### 2. `tddy-lsp-executor` off `tddy-lsp` (P208)

`src/lib.rs`:

- `use tddy_lsp::registry::workspace_root_for_on;` and `use tddy_lsp::{…}` (`:18–:22`) become
  `use tddy_lsp_api::api::{language_for_target_type, workspace_root_for_on, Diagnostic, DocumentSource, LanguageId, Location, LspAllowList, LspKey, LspQueries, LspServers, Position, Range, SymbolInfo};`.
  Delete `use tddy_task_api::api::Tasks;` (`:23`).
- `register` (`:30`) is
  `pub fn register(fs, tasks: Arc<dyn Tasks>, allow: LspAllowList, idle_timeout: Duration, build_lister: Arc<dyn BuildTargetLister>) -> LspRegistry`.
  It becomes
  `pub fn register(fs: Arc<dyn tddy_fs_contract::Fs>, allow: LspAllowList, servers: Arc<dyn LspServers>, build_lister: Arc<dyn BuildTargetLister>)`.
- The field `registry: LspRegistry` (`:47`) becomes `servers: Arc<dyn LspServers>`.
- `pub fn with_fs(allow, tasks, idle_timeout, fs, build_lister) -> Self` (`:55`) becomes
  `pub fn with_fs(allow: LspAllowList, servers: Arc<dyn LspServers>, fs: Arc<dyn tddy_fs_contract::Fs>, build_lister: Arc<dyn BuildTargetLister>) -> Self`.
- Delete `pub fn registry(&self) -> LspRegistry` (`:72`).
- `service_for` (`:128`) returns `Result<(Arc<dyn LspQueries>, String), String>` and calls `self.servers.bind_target(key, &srcs)` (`:140`).
  `workspace_diagnostics` calls `self.servers.get_or_spawn(key)` (`:233`).
  Each `service.client.<query>(…)` becomes `service.<query>(…)`.
- Unit tests: `rust_executor()` (`:366`) passes `std::sync::Arc::new(NoServers)`. `NoServers` is a test-local `LspServers` whose
  methods are `unreachable!("availability starts no server")`. Delete `use tddy_task_contract::MemTasks;` (`:302`).

`src/index_backed.rs`: change `tddy_lsp::{Diagnostic, Location, Position, Range, SymbolInfo}` (`:32`) to `tddy_lsp_api::api::{…}`.
In its tests, do the same for `tddy_lsp::{LanguageId, LaunchSpec}` (`:508`) and `tddy_lsp::LspError` (`:539`). The trait it implements
there names `tddy_lsp::LspError`, which is the same type through the re-export. T21's `tddy_code_restructuring` import (`:507`) stays.

`tests/shared_server_acceptance.rs` moves to the new package `tddy-lsp-executor/whole/wiring-tests`. Its Cargo name is
`tddy-lsp-executor-whole-wiring-tests`, its class `wiring_tests_only`, and the file goes to `tests/shared_server_acceptance.rs`.
It moves because it needs the real registry.

- `tddy_core::toolcall::lsp` becomes `tddy_toolcall::toolcall::lsp`.
- The executor is built as `TddyLspExecutor::with_fs(allow.clone(), Arc::new(LspRegistry::new(allow, tasks.clone(), Duration::from_secs(60))), tddy_fs_testing::disk_fs(), Arc::new(YamlTargetLister))`,
  using `LspRegistry::new(allow: LspAllowList, tasks: Arc<dyn Tasks>, idle_timeout: Duration) -> Self` (`tddy-lsp/src/registry.rs:78`).
- Dev deps: `//packages/tddy-lsp-executor`, `//packages/tddy-lsp`, `//packages/tddy-build/api:api`, `//packages/tddy-toolcall`,
  `//packages/tddy-task/api`, `//packages/tddy-task/contract:tddy-task-contract` and `//packages/tddy-fs-testing`.
  Crates: `serde_json` and `tokio`.
- `test_bins = {"fake_lsp": "//packages/tddy-lsp:bin-fake_lsp"}`.
- Register it the way `tddy-host-roster/whole/wiring-tests` is registered:
  - root `Cargo.toml` members;
  - both lists in root `BUILD.bazel` (`workspace-cargo-files` and `FLAT_DEPENDENCY_PACKAGES`);
  - `crates.json`;
  - a `README.md`;
  - a hand-written `Cargo.lock` entry.

`tddy-lsp-executor` itself:

- `BUILD.bazel`: replace `//packages/tddy-lsp` with `//packages/tddy-lsp/api`, and drop `//packages/tddy-task/api`.
  Drop the `tddy-task-contract` dev dep, `test_bins`, and the `bin-fake_lsp` alias.
- `Cargo.toml`: drop `[[bin]] fake_lsp`, `tddy-task`, `tddy-task-contract` and `serial_test`. Keep `tddy-lsp`, with a comment that it
  stands in for the `:api`.

Wiring. Both callers already depend on `tddy-lsp`, `tddy-task` and `tddy-fs`.

- `tddy-daemon/src/runtime/mount_host.rs:534–546`:
  - first build `let lsp_registry = tddy_lsp::LspRegistry::new(tddy_lsp::LspAllowList::rust_only(), std::sync::Arc::new(task_registry.clone()) as std::sync::Arc<dyn tddy_task::Tasks>, Duration::from_secs(300));`;
  - call `with_fs(tddy_lsp::LspAllowList::rust_only(), Arc::new(lsp_registry.clone()), …)`;
  - set `self.tasks.lsp_idle_reaper = Some(lsp_registry);`.

  `runtime/tasks.rs:56, :345` do not change.
- `tddy-sandbox-app/src/main.rs:632–640`:
  - build the `LspRegistry` the same way, from `TaskRegistry::new()` and 300 s;
  - call the new `register(Arc::new(tddy_fs::DiskFs), tddy_lsp::LspAllowList::rust_only(), Arc::new(lsp_registry.clone()), <the same build lister>)`;
  - keep the reaper loop (`:641–648`) on `lsp_registry`.

### 3. `tddy-code-analysis/api` (new; crate `tddy_code_analysis_api`) and the `CodeAnalysis` port (P196)

`api/BUILD.bazel`:
`tddy_rust_api(crate_name = "tddy_code_analysis", crates = ["anyhow", "serde", "serde_json", "syn-2.0.118", "thiserror-2.0.18"])`.

- The crate `BUILD.bazel`: `has_api = True`.
- `src/lib.rs`: `pub use tddy_code_analysis_api::api;`.
- Add `"tddy-code-analysis/api"` to `FLAT_DEPENDENCY_PACKAGES`.

Items that move. Each source file keeps a `pub use` of what it lost, and each item keeps its derives.

- `api/error.rs`: `pub type Result<T>` (`src/error.rs:5`) and `pub enum AnalysisError` (`:8`), moved whole.
- `api/values.rs`:
  - `pub enum CaptureProgress<'a>` (`src/coverage.rs:89`);
  - `DuplicateGroup` (`src/duplicate_tests.rs:11`), `SubsetRelation` (`:17`) and `DuplicateAnalysis` (`:26`);
  - `FunctionComplexity` (`src/complexity.rs:11`);
  - `FunctionMetric` (`src/crap.rs:8`) and `JoinResult` (`:18`);
  - `pub fn report_path(coverage_dir: &Path) -> std::path::PathBuf` (`src/report.rs:68`).
- `api/port.rs`: `pub trait CodeAnalysis: Send + Sync`. The trait is synchronous, because callers already wrap it in
  `spawn_blocking`. The fs and the warm cache are the implementation's own, not parameters.
  - `fn capture_coverage(&self, crate_path: &Path, coverage_dir: &Path, cancelled: &dyn Fn() -> bool, progress: &mut dyn FnMut(CaptureProgress<'_>)) -> Result<()>`
    replaces `capture_coverage_on(fs: &dyn tddy_fs_contract::Fs, crate_path: &Path, coverage_dir: &Path, cancelled: &dyn Fn() -> bool, progress: &mut dyn FnMut(CaptureProgress<'_>)) -> Result<()>` (`src/coverage.rs:127`).
  - `fn generate_report(&self, coverage_dir: &Path, crate_root: &Path) -> Result<JoinResult>` replaces
    `generate_report_on(fs: &dyn tddy_fs_contract::Fs, coverage_dir: &Path, crate_root: &Path, cache: &dyn ComplexityCache) -> Result<JoinResult>` (`src/report.rs:21`).
  - `fn generate_duplicate_tests_report(&self, coverage_dir: &Path, out_dir: &Path, min_signature: usize, subset_ratio: f64, include_test_sources: bool, cancelled: &dyn Fn() -> bool) -> Result<DuplicateAnalysis>`
    replaces `generate_duplicate_tests_report_on(fs, coverage_dir, out_dir, min_signature, subset_ratio, include_test_sources, cancelled)` (`src/report.rs:116`).
  - `fn file_complexity(&self, source: &str) -> Result<Vec<FunctionComplexity>>` replaces
    `cached_file_complexity(cache: &dyn ComplexityCache, source: &str) -> Result<Vec<FunctionComplexity>>` (`src/complexity_cache.rs:59`).
- `api/mod.rs` declares `pub mod error; pub mod port; pub mod values;` and has
  `pub use error::{AnalysisError, Result}; pub use port::CodeAnalysis; pub use values::{report_path, CaptureProgress, DuplicateAnalysis, DuplicateGroup, FunctionComplexity, FunctionMetric, JoinResult, SubsetRelation};`.

The implementation goes in a new `src/warm.rs`:

- `pub struct WarmCodeAnalysis { fs: Arc<dyn tddy_fs_contract::Fs>, scores: InMemoryComplexityCache }`, built by
  `pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self`. Its cache starts as `InMemoryComplexityCache::default()` (`complexity_cache.rs:103`).
- `impl CodeAnalysis`: each method calls the free function it replaces with `&*self.fs` and `&self.scores`.
- `src/lib.rs` gets `pub mod warm; pub use warm::WarmCodeAnalysis;`.

`tddy-index-daemon`:

- `CodeIndexPorts` (`src/service.rs:44`) gains `pub analysis: std::sync::Arc<dyn tddy_code_analysis_api::api::CodeAnalysis>`.
  `new` (`:78`) and `with_supports` (`:89`) pass it to `WorkspaceIndex::new`.
- `WorkspaceIndex::new` (`src/index.rs:127`):
  - Its signature becomes `pub fn new(servers: LspRegistry, fs: Arc<dyn tddy_fs_contract::Fs>, git: tddy_git_exec_contract::GitProgram, analysis: Arc<dyn CodeAnalysis>) -> Self`.
  - Replace the field `scores: Arc<InMemoryComplexityCache>` (`:102`, `:136`) with `analysis`.
  - Replace `pub fn complexity_scores(&self) -> Arc<InMemoryComplexityCache>` (`:271`, doc `:251–:254`) with
    `pub fn analysis(&self) -> Arc<dyn CodeAnalysis>`.
  - Delete the import at `:27`.
- `src/analyze.rs`:
  - Imports `:15–:21` come from `tddy_code_analysis_api::api`.
  - At `:64`, `capture_coverage_on(&*fs, &crate_path, &coverage_dir, &cancelled, …)` becomes `analysis.capture_coverage(&crate_path, &coverage_dir, &cancelled, …)`.
  - At `:117`, `generate_report_on(&*fs, &coverage_dir, &crate_path, scores.as_ref())` becomes `analysis.generate_report(&coverage_dir, &crate_path)`.
  - At `:171`, `generate_duplicate_tests_report_on(&*fs, …)` becomes `analysis.generate_duplicate_tests_report(…)`.
  - At `:234`, `cached_file_complexity(scores.as_ref(), &source)` becomes `analysis.file_complexity(&source)`.
    `fs.read_to_string(&file)` stays on the index fs.
  - `tddy_code_analysis::Result<T>` (`:274`) becomes `tddy_code_analysis_api::api::Result<T>`.
  - `analysis` is `index.analysis()`, captured where `index.fs_arc()` and `index.complexity_scores()` were.
- `src/status.rs:10`: `use tddy_code_analysis_api::api::AnalysisError;`.
- `BUILD.bazel`: replace `//packages/tddy-code-analysis` with `//packages/tddy-code-analysis/api`. `Cargo.toml` keeps `tddy-code-analysis`, with a comment.
- Wiring: `whole/src/main.rs:191` sets `analysis: Arc::new(tddy_code_analysis::WarmCodeAnalysis::new(Arc::new(tddy_fs::DiskFs)))`.
  Add `//packages/tddy-code-analysis` to `whole/BUILD.bazel`, and `tddy-code-analysis` to `whole/Cargo.toml` and its `Cargo.lock` entry.

Tests:

- Add `tests/no_analysis/mod.rs` with `pub struct NoAnalysis;`. Its `impl CodeAnalysis` makes every method
  `unreachable!("this test asks for no analysis")`.
- Each `CodeIndexPorts { … }` below gets `analysis: std::sync::Arc::new(no_analysis::NoAnalysis),`, and its file gets `mod no_analysis;`:
  - `activity_log_acceptance.rs:84`
  - `extension_verify.rs:84`
  - `wait_heartbeat_acceptance.rs:50`
  - `root_progress_acceptance.rs:45`
  - `live_plans_acceptance.rs:36`
  - `code_index_service_acceptance.rs:50, :79, :1445`
  - `language_servers_on_first_use_acceptance.rs:256, :282`
  - `extension_anchors.rs:98`
  - `warm_index_production.rs:57`
  - `extension_references.rs:129`
  - `spawn_record_acceptance.rs:33`
- The fourth argument also goes to `tree_changes_acceptance.rs:31` (`WorkspaceIndex::new`).
- The six analysis tests move unchanged into the new package `tddy-index-daemon/whole/wiring-tests`
  (`tddy-index-daemon-whole-wiring-tests`, class `wiring_tests_only`), as `tests/analysis_acceptance.rs`. They are
  `code_index_service_acceptance.rs:1008–1194`, from the "Analysis" banner through
  `refuses_duplicate_tests_before_any_coverage_has_been_captured`.
  - The helpers they use are copied with them: `a_host_over_fake_language_servers` (`:37`), `a_workspace_holding` (`:89`),
    `unary_at` (`:113`) and `stream_at` (`:141`).
  - The host there passes `analysis: Arc::new(tddy_code_analysis::WarmCodeAnalysis::new(tddy_fs_testing::disk_fs()))`.
  - Dev deps: `tddy-index-daemon`, `tddy-code-analysis`, `tddy-code-restructuring`, `tddy-lsp`, `tddy-task`, `tddy-rpc`,
    `tddy-fs-testing` and `tddy-workspace-bins`. Crates: `prost`, `tempfile` and `tokio`.
  - Set `test_bins = {"fake_lsp": "//packages/tddy-lsp:bin-fake_lsp"}` and `test_toolchain = True`.
  - Register it as in step 2.

### 4. `tddy-lsp-executor/api` (new; crate `tddy_lsp_executor_api`) (P376)

`api/BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_lsp_executor", dev_crates = ["serial_test"])`.

- `api/lsp_tools.rs` is `src/lsp_tools.rs` moved whole. It holds `LSP_TOOLS_ENV` (`:14`), `LSP_TOOL_NAMES` (`:17`) and
  `LspToolDef` (`:28`), plus `pub fn lsp_tool_catalog() -> Vec<LspToolDef>` (`:35`), `pub fn lsp_tools_enabled() -> bool` (`:79`) and
  their tests.
- `api/mod.rs`: `pub mod lsp_tools;`.
- In `tddy-lsp-executor`:
  - `src/lib.rs:8` `pub mod lsp_tools;` becomes `pub use tddy_lsp_executor_api::api::lsp_tools;`;
  - `has_api = True`;
  - add `"tddy-lsp-executor/api"` to `FLAT_DEPENDENCY_PACKAGES`.
- `tddy-tools`:
  - `src/server.rs:208, :1019`, `src/exec_tool_admission.rs:124` and `tests/lsp_tool_advertisement_acceptance.rs:12` use
    `tddy_lsp_executor_api::api::lsp_tools::…`;
  - `BUILD.bazel` replaces `//packages/tddy-lsp-executor` with `//packages/tddy-lsp-executor/api`;
  - `Cargo.toml` keeps the crate, with a comment.

### 5. Contract

Delete `tools/flat-dependencies/allowlist/{P196,P208,P376}.json`. The new edges are of two kinds:

- deep module to `:api`: lsp-executor to `tddy-lsp/api`, index-daemon to `tddy-code-analysis/api`, and tools to
  `tddy-lsp-executor/api`;
- wiring to an implementation: index-daemon-whole to `tddy-code-analysis`, and the two wiring-tests packages.

No row is added.
### Reachability of existing items (rule 3b)

Items imported from an existing api, library, contract or module, at the path the caller writes:

- `tddy_build_api::api::{BuildTargetLister, BuildListQuery}`: `tddy-build/api/mod.rs:30`. `BuildError`: `:31`.
  `load_build_manifest`: `:33–34` (`pub use manifest::{load_build_manifest, …}`). The module root is `tddy-build/api/lib.rs` (`#[path = "mod.rs"] pub mod api;`).
- `tddy_task_api::api::Tasks`: `tddy-task/api/mod.rs:14–15` (`pub use tddy_task_contract::{… Tasks, …}`).
- `tddy_task_contract::MemTasks`: `tddy-task/contract/src/lib.rs:14` (`pub use crate::mem::MemTasks;`).
- `tddy_fs_contract::Fs`: defined at the crate root, `tddy-fs/contract/src/lib.rs:52` (`pub trait Fs`).
- `tddy_toolcall::toolcall::lsp::{LspExecutor, LspQuery}`: `tddy-toolcall/src/lib.rs:7` (`pub mod toolcall;`) and
  `tddy-toolcall/src/toolcall/mod.rs:17` (`pub mod lsp;`). The items are defined at `lsp.rs:31` and `:14`.
- `tddy_lsp::{LspRegistry, LspAllowList, LanguageId, LaunchSpec}`, used in wiring and wiring tests: `tddy-lsp/src/lib.rs:21–23, :29`
  (`pub use allowlist::{…}` and `pub use registry::{DocumentSource, LspKey, LspRegistry, LspService}`). Both lines are kept after the move.
- `tddy_code_analysis::WarmCodeAnalysis` (wiring only) is new. Step 3 adds `pub use warm::WarmCodeAnalysis;` to `src/lib.rs`.

The new apis are named by their crate names: `tddy_lsp_api::api`, `tddy_code_analysis_api::api` and `tddy_lsp_executor_api::api`.
Every `pub use` the plan adds to an api `mod.rs` is listed in that step.


## Verification

Run the node-brief gates. Build `-Dwarnings` over every changed and new package: tddy-lsp (and its api),
tddy-lsp-executor (and its api), tddy-code-analysis (and its api), tddy-index-daemon (and whole), tddy-tools, tddy-daemon,
tddy-sandbox-app, and the two wiring-tests packages. Also run `//tools/flat-dependencies:all`,
`bash scripts/run-ci-script-checks.sh`, and rustfmt on the changed `.rs` files.

## Decisions

- **P67, P199, P411, P197, P410, P372 and T21 are restored, not cut.** Each needs a prerequisite that is too large to plan
  exactly inside this node:
  - **P67, and P199 and P411 with it.** `tddy-code-restructuring` holds `Arc<LspClient>` in 51 places across its runner,
    backends and `Options`. It builds its own `LspRegistry` (`restructure_cli.rs:139`). It uses
    `request_abandonable<A: Future>` (`lsp_bridge.rs:82`), which a `dyn` port cannot carry as it is. About 75 test suites
    start a real client through `tests/harness` and would have to move to a wiring-tests part.
    `tddy-index-daemon` and `tddy-zed-extensions` pass their clients into those signatures.
  - **P197, P410, P372 and T21** need a `tddy-code-restructuring/api` carrying the plan and backend vocabulary
    (`LanguageSupport`, `LanguageBackend`, `RefactorOp`, `Resolution`, `RestructureError`, …) and a runner port.
    `tddy-index-daemon` drives the runner's internals (`open_plan_run`, `group_gate`, `PlanStore`), and
    `tddy-zed-extensions` reuses `ServerBackend`. That is the size split of a crate with 41,588 production lines.

  These rows need dedicated nodes. They do not need a product decision, and the orchestrator schedules them.
- `workspace_root_for_on` and `workspace_root_within_on` go into `tddy-lsp/api`. They read through the `Fs` port, as the
  `tddy-changeset/api` readers do (`store.rs:25`). A library part was the alternative, and it would also need `LspError`
  in a library.
- `lsp_tools_enabled`, an env gate over a protocol constant, goes into the `tddy-lsp-executor` api together with the constant.
- `CodeIndexPorts.analysis` is required. An optional field would add a branch for a missing port; the cost of requiring
  it is a stub in 13 test files.
- `AnalysisError`'s `#[from]` variants bring `syn`, `anyhow` and `serde_json` into the code-analysis api. None of them is
  a new external crate.
