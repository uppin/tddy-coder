# The filesystem port (`tddy-fs`)

Every disk read and write in tddy goes through `Fs`, so behaviour that depends on disk is driven
against `MemFs` in a test and against `DiskFs` in production.

## Where the pieces are

| Package | Class | Holds |
|---|---|---|
| `tddy-fs-contract` (`contract/`) | contract | `Fs`, `FsKind`, `FsMetadata`, the read helpers and `AsyncFs` (feature `tokio`); no adapter, so no disk I/O of its own |
| `tddy-fs-mem` (`mem/`) | library | `MemFs` |
| `tddy-fs` | deep module | `DiskFs`, the free atomic-write functions; re-exports the two packages above |
| `tddy-fs-testing` | library for tests | a `DiskFs` of its own and `MemFs`, for the tests of a module that may not depend on `tddy-fs` |

A deep module depends on `tddy-fs-contract` only and takes `Arc<dyn Fs>` (or `&dyn Fs`, or
`AsyncFs`) from its caller; whoever composes it passes `DiskFs`.

`tddy-fs-testing`'s `DiskFs` repeats the production adapter on purpose. An adapter that does disk
I/O is neither a library nor a contract, which are the only things a library for tests may depend
on, and the flat-dependency guard refuses a `#[path]` include of another module's source. The
conformance suite runs both adapters, so a change to one that the other does not follow fails.

## The trait

`Fs` is object-safe; crates hold it as `Arc<dyn Fs>` (or `&dyn Fs` for one call):

- reads: `read`, `read_to_string`, `read_from` (bytes from an offset; the default slices a whole read, `DiskFs` seeks, `MemFs` slices and counts only sliced bytes in `bytes_read`)
- writes: `write` (truncating), `append`, `write_atomic` / `write_atomic_with_mode` (below),
  `hard_link` (never replaces an existing link, so a first-boot race keeps one winner),
  `create_new` (exclusive create: fails with `AlreadyExists` when anything is already there, so
  the check and the creation are one atomic step), `create_new_with_mode` (the same at exactly a
  mode, never wider, not even briefly), `copy` (file copy, `IsADirectory` on a directory
  source on both adapters)
- directories: `create_dir_all`, `create_dir_all_with_mode` (mode rides on the creation, never
  wider, not even briefly), `remove_dir` (empty only), `remove_dir_all`, `read_dir` (full
  paths, sorted), `rename`
- metadata: `metadata`, `metadata_follow` (what `execve` sees through a final symlink),
  `FsMetadata` (kind, length, Unix mode, mtime, owning uid, device and inode numbers), `exists`,
  `set_mode`, `canonicalize`
- kinds: `FsKind` covers files, directories, symlinks and unix-domain sockets
- read helpers: `first_existing_file(fs, candidates)` (returns the first candidate path that
  resolves via `metadata_follow` to a regular file) and `regular_files_in(fs, dir)` (returns
  `(path, len)` for regular files in `dir`, empty when `dir` is absent, following symlinks via
  `metadata_follow`)

## Where `DiskFs` is built

`DiskFs` is built at program entry points. `tddy-daemon` builds it and passes it to
`tddy-daemon-rpc`, `tddy-session-lifecycle` and `tddy-telegram-control`, which depend on the
contract only. A program whose library is a deep module has its `main` in a `wiring` part that
builds the adapters and hands them to the library: `tddy-index-daemon/whole`,
`tddy-sandbox-runner/whole`, `tddy-supervisor/whole` and `tddy-sandbox-qemu/whole`;
`tddy-session-sync-cli` does the same for session sync, and builds the git program as well.

## The atomic write

`write_atomic(path, contents, mode)` replaces `path` so a reader sees the whole old file or the
whole new one. Missing parents are created. With `mode` the replacement is created at exactly that
mode (never wider, not even briefly); without it an existing target's mode is carried over. On
failure `path` is untouched and no swap file is left behind.

On disk the write goes through a per-call swap file beside the target
(`.<basename>.<pid>.<uuid>.swap`, created `create_new`), `write_all` + `sync_all`, then `rename`
over the target and a best-effort directory `fsync`. The free functions `write_atomic`,
`write_atomic_with_mode` and `write_atomic_labelled` (which folds the path into the error) are
this operation on `DiskFs`.

## The adapters

- `DiskFs` runs every operation on the process's filesystem.
- `MemFs` holds an in-memory tree of files, directories and modes, with the same atomic-write
  guarantees. `fail_next_write(kind)` fails the next write part-way with that `io::ErrorKind`
  (consumed once, tree left unchanged); `paths()` lists every path the tree holds, sorted.
- `AsyncFs` (the `tokio` feature) runs the port on tokio's blocking pool, as `tokio::fs` does
  with `std::fs`; `sync()` borrows the port underneath for calls that are fine blocking.

`DiskFs`, the test adapter of `tddy-fs-testing` and `MemFs` pass one shared conformance suite, including the atomic-write failure cases,
so whatever a test pins on `MemFs` holds on `DiskFs`.

## Migrating a crate onto the port

An existing free function keeps its signature and delegates to a new `<fn>_on(fs: &dyn Fs, …)`
(or `Arc<dyn Fs>` where the result keeps writing) with `DiskFs`. Tests call the `_on` form with
`MemFs`; callers outside the migrated crate are untouched.

`tddy_fs_testing::direct_disk_io_in(crate_dir)` (in the `tddy-fs-testing` `library_for_tests`
crate, which depends on `tddy-fs-contract` and `tddy-fs-mem` only) reports every place under `src/` where production
code reaches the disk without the port — `std::fs`, `tokio::fs`, or a bare `fs::` path — skipping
`#[cfg(test)]` items and comments. A symlink to a `.rs` file is scanned like the file it names
(Bazel lays a test's data out as symlinks, and a guard that skipped them would scan nothing and
pass); a symlinked directory is not followed. Each migrated crate runs it over itself in
`tests/fs_port.rs` and takes `tddy-fs-testing` as a dev-dependency.

## Migrated crates

`tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-daemon-sandbox`, `tddy-daemon-rpc`, `tddy-daemon`
and `tddy-daemon-livekit` do their disk I/O through the port: guards plus one `MemFs` behaviour
test per crate in each crate's `tests/fs_port.rs`. A socket file in a directory listing is an
endpoint, not a manifest — consumers matching on `FsKind` handle `Socket` beside files and
symlinks (for example the session listing skips it the way it skips unreadable entries).

`tddy-actions`, `tddy-build`, `tddy-credential-sync`, `tddy-git`, `tddy-lsp`, `tddy-metrics-store`,
`tddy-sandbox-cgroups`, `tddy-semantic-index` and `tddy-session-store` depend on the contract only.
They have no `DiskFs` convenience form: every function that touches disk takes the port, and so
does `tddy-bsp`, which builds on them.

`tddy-changeset`, `tddy-session-actions`, `tddy-session-catalog`, `tddy-session-worktree`,
`tddy-toolcall` and `tddy-zed-extensions` depend on the contract only as well, their tests on
`tddy-fs-testing`: none of them builds a filesystem, and the caller passes the port. A function
that had a `<fn>_on` form keeps that name; one that had none takes the port as a parameter (after
`git`, where it takes one). `tddy-app-debug`'s `SessionsDirSource` and `tddy-screen-sharing`'s
`ScreenSharingServiceImpl`, which pass the port on to them, take `Arc<dyn Fs>` from the wiring.

`tddy-workflow-recipes`, `tddy-discovery` and `tddy-coding-subagent` depend on the contract only
too, their tests on `tddy-fs-testing`, and have no `DiskFs` convenience form: the `<fn>_on` names
are the only ones. What does I/O from a struct takes `Arc<dyn Fs>` in its constructor — the
disk-reading recipes (`TddRecipe::new(fs)` and likewise `TddSmallRecipe`, `BugfixRecipe`,
`GrillMeRecipe`, `MergePrRecipe`; `resolve_workflow_recipe_from_cli_name(name, fs)`), their hooks
and `PlanTask`, `SpecializedAgentBackend::from_def(def, fs)`, `CodebaseAccess::local(fs)`,
`CodingAgentSession::start*`, `UsageReading` and `DeferredTurn`. `tddy-demo-vm-service` takes the
port it reads `demo-plan.md` through from its host (`DemoVmState::fs`).

`tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-model-registry` and
`tddy-vm` depend on the contract only as well, their tests on `tddy-fs-testing`, and have no
`DiskFs` convenience form. Long-lived values hold `Arc<dyn Fs>` from their constructor
(`AgentToolSockets`, `OsUserShell`, `BackendUserRunner`, `FirstLoginEnrolment`), and
`spawn_worker_for(choice, fs)` takes it. `tddy-sandbox-runner`'s library takes the port at its
entry points (`run_sandbox_runner`, `run_exec_plan`, `run_workspace_tool_runner`,
`connect_sandbox_client`); its binary's wiring part builds `DiskFs`.

`tddy-worktree-service`, `tddy-host-service`, `tddy-tool-engine` and `tddy-session-files` depend on
the contract only as well, their tests on `tddy-fs-testing`, and have no `DiskFs` convenience form
or `Default` that builds one. Long-lived values take `Arc<dyn Fs>` in their constructor
(`WorktreeServiceImpl`, `RemoteGitServiceImpl`, `HostServiceImpl`, `FileHostRegistry`,
`FileHostKeypair`, `FileHostDesktopTargetStore`, `HostKeyPins`, `SubprocessHostToolingProbe`,
`SpawnedHostUserFiles`, `WellKnownAgentSockets`, `GithubCli::on_spawn_child_path`,
`LocalShell::with_fs`, `StartLedger`, `ContextSyncer`), and `execute_tool` takes the port as its
first argument. The first two also use `tddy-fs-mem`, for the `test_util` modules they compile into
their libraries. Their callers pass the port: `tddy-model-registry` hands its store's to the tool
engine, and the crates that still depend on `tddy-fs` pass `DiskFs`.

`tddy-sandbox-darwin`, `tddy-session-agents`, `tddy-daemon-sandbox`, `tddy-session-activity`,
`tddy-cli-sessions`, `tddy-daemon-livekit` and `tddy-host-roster` depend on the contract only as
well, their tests on `tddy-fs-testing`, and build no filesystem. Long-lived values hold
`Arc<dyn Fs>` from their constructor (`CliSessionManager`, `TabRosterStore`,
`JailedWorkspaceSandboxProvisioner`, `SessionAgentRosterStore`,
`SessionRoomRegistry`, `HostRosterStore`, `LaunchScriptStore`, `SessionDirRosterSource`,
`ConfiguredSessionOwners`), `HostRosterDeps` and `AgentTmuxStart` carry it as a field, and free
functions take it as a parameter. `tddy-sandbox-qemu`'s library takes the port at its entry points
too; its binary's wiring part builds `DiskFs`. Their callers
pass the port.

`tddy-agent-launch`, `tddy-coder`, `tddy-session-split` and `tddy-tools` depend on the contract only as well, their
tests on `tddy-fs-testing`, and build no filesystem: the functions that only supplied `DiskFs` are gone, so callers use
the `<fn>_on` names (`start_workspace_session_on`, `start_agent_clone_session_on`, `plan_host_pty_on`,
`sandboxed_start_route_on`, `persisted_at_on`, ...). Long-lived values hold the port from their constructor
(`HostSessionSockets::new(framing, fs)`, `PermissionServer::new(fs)`, `LaunchSessions.fs`, `SplitSessions`), and
neither `HostSessionSockets` nor `PermissionServer` has a `Default`. The wiring crates, the binaries and the
libraries that still depend on `tddy-fs` pass `DiskFs`.

`tddy-session-files`, `tddy-session-sync`, `tddy-subagent-worktree`, `tddy-session-worktree` and
`tddy-worktree-service` do theirs through the port too: guards in each crate's `tests/fs_port.rs`,
`MemFs` behaviour tests where the contract names them, and the readers, listings, measurements and
mirrors behind `<fn>_on` seams with `DiskFs` only at composition roots (service constructors,
request handlers, and backward-compat wrappers for callers outside the migrated crates). Async
call sites go through `AsyncFs` (including the new `copy` facade); git-subprocess-bound paths
(mirror, conversation worktrees, scratch-index seeding) inject the handle but bind `DiskFs`, since
a `MemFs` could never back the repositories git itself reads and writes.

`tddy-session-activity`, `tddy-usage`, `tddy-log` and `tddy-cli-sessions` do theirs through the
port too: guards in each crate's `tests/fs_port.rs`, the session stores and service behind
struct-held handles (`ActivityPorts.fs`, per-store `Arc<dyn Fs>`, the notification log and watch
store), free functions behind `<fn>_on` seams, and the logger on the handle its initialiser is
given. What the port cannot express stays off it and is recorded in
the changeset: glob matching and sqlite in `tddy-usage`, `chown`/`dup2` via `libc`, and the
`/proc` zombie check.

`tddy-agent-launch`, `tddy-agent-backend`, `tddy-coding-subagent`, `tddy-agent-skills` and
`tddy-coding-agent-specs` do theirs through the port too: guards in each crate's
`tests/fs_port.rs`, launches behind `LaunchSessions.fs` and threaded `<fn>_on` seams, backends
behind held handles (`TurnFiles`, `UsageTap`, `SpecHeadlessBackend`), and the
conversation log appended per line through the port. What the port cannot express stays off it
and is recorded in the changeset: process spawning and socket binding.

`tddy-supervisor` and `tddy-spawn` do theirs through the port too: guards in each crate's
`tests/fs_port.rs`, the supervisor and cgroup broker behind held handles, spawner entry points
behind `<fn>_on` seams. Descriptor-bound operations (socket-directory `fstat`/`fchown`,
child stdio, pipe ends) stay on `libc`/`OwnedFd` and are recorded in the changeset.

`tddy-sandbox`, `tddy-sandbox-app`, `tddy-sandbox-recipes`, `tddy-sandbox-runner`,
`tddy-sandbox-cgroups` and `tddy-sandbox-darwin` do theirs through the port too: guards in
each crate's `tests/fs_port.rs`, materialize/walk/context behind `<fn>_on` seams, the runner
and the app behind installed handle statics. Link creation/reading, ownership and fd acts
stay on `libc` and are recorded in the changeset.

`tddy-workflow`, `tddy-workflow-engine`, `tddy-workflow-recipes`, `tddy-changeset`,
`tddy-tool-engine`, `tddy-task` and `tddy-actions` do theirs through the port too: guards in
each crate's `tests/fs_port.rs`, session-file formats and the artifact writer behind
`<fn>_on` seams, held handles on `BackendInvokeTask`, the hook structs, `SessionWorkQueues`,
`StartLedger` and `LocalShell`. Temp files handed to an external process by path (`curl`
for merge-pr) go through the disk port only and are recorded in the changeset.

`tddy-code-restructuring`, `tddy-code-analysis`, `tddy-index-daemon`, `tddy-lsp`,
`tddy-lsp-executor`, `tddy-semantic-index` and `tddy-bsp` do theirs through the port too:
guards in each crate's `tests/fs_port.rs`, the restructure run state and gates behind
held handles (`Options`, `Workspace`, `PlanStore`, `WorkspaceIndex`), file reads and
writes behind `<fn>_on` seams. The journal append rides `Fs::append` without the fsync
it used to do — a durable-append op is missing port surface, recorded in the changeset.
The restructuring engine builds no filesystem: it depends on `tddy-fs-contract`, and its
caller passes the port to `Options::new`, `PlanStore::with_fs`, `RustSupport`,
`SupportRegistry::with_builtins` and the backend's constructors.

`tddy-vm`, `tddy-host-service`, `tddy-git`, `tddy-projects`, `tddy-discovery`,
`tddy-github`, `tddy-git-clone` and `tddy-credential-sync` do theirs through the port
too: guards in each crate's `tests/fs_port.rs`, held handles on the VM library/manager,
the host stores and the discovery executors, the async build pipelines over an
`AsyncFs`. Descriptor acts (the `/dev/kvm` probe, `O_NOFOLLOW` log opens) and streamed
reads of large images stay on `libc` and are recorded in the changeset.

Every remaining production crate does its disk I/O through the port too — held handles
on `Presenter`, the telegram harness and the model registry store, `<fn>_on` seams on
the file formats, an `AsyncFs` in the async paths, `DiskFs` only at composition roots
and old-name wrappers.
