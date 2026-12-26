# Session resolution (`session_source`)

A `tddy-tools` process reports to one session: the toolcall socket `submit`, `ask`, `transition`
and the MCP server's relays talk to, with the session's directory, repository and remote tool
environment, and the operator-notify session `tddy-tools notify` and `tddy-tools rename-session` read. Neither a headless coding
agent's environment nor a daemon-launched CLI agent's (claude-cli, cursor-cli, any `*-cli` agent)
carries a `TDDY_*` variable, so the `tddy-tools` it runs — from its shell (`tddy-tools submit …`, the
command every workflow prompt names; `tddy-tools notify`) or as its MCP server, which runs in the
agent's working directory — cannot learn its session from the environment.

## Resolution order

`session_source::resolve_session_with_file(explicit_socket, explicit_session_file, cwd, env)`
takes the first of three sources that names a session (`resolve_current_session_with_file(socket,
session_file)` applies it to this process's cwd and environment; `resolve_session` and
`resolve_current_session` delegate with `None` for the session file):

1. **`--socket <path>`** — an explicit socket on the command line (`SessionSource::Arg`). Not
   pre-checked on disk.
2. **`--session-file <path>`** — an explicit path to a session pointer file, read directly via
   `tddy_agent_backend::session_pointer::read_session_pointer_on` (`SessionSource::PointerFile(path)`).
   No ancestor directory is ever consulted: a `.tddy/session.json` in the cwd or above it is
   ignored, and repositories and worktrees hold no session pointer of their own. A missing file is
   `UnreadablePointer { path, cause: Invalid(...) }`; invalid JSON, a dead owner on this host
   (`OwnerGone`), or a missing socket (`SocketMissing`) is also `UnreadablePointer`, never
   silently skipped.
3. **Session-naming environment variables** (`SessionSource::Env`) — `TDDY_REMOTE_SESSION_ID`,
   `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, or `TDDY_SOCKET`,
   ignoring values that are empty after trimming. When any is set, resolution returns immediately
   without touching the filesystem; it populates `socket` from `TDDY_SOCKET` and `session_dir` from
   `TDDY_SESSION_DIR` when non-empty after trimming, leaving `repo_dir: None`, `remote` empty, and
   `notify` empty so `adopt_session` never imports a foreign pointer's fields.

Every session keeps its pointer as `session.json`
(`tddy_agent_backend::session_pointer::SESSION_POINTER_FILENAME`, see
[tddy-agent-backend architecture § Backend](../../tddy-agent-backend/docs/architecture.md#backend-backend), *Session pointer and turn files*)
inside its own directory under `<tddy_home>`: `<tddy_data_dir>/sessions/<session_id>/session.json`,
`<session_dir>/context/session.json` for a split agent's context dir, `<tddy_data_dir>/headless/<conversation>/session.json`
for a headless conversation, `$HOME/.tddy/sessions/<session_id>/session.json` on an ssh target, or
`~<user>/.tddy/sessions/<session_id>/session.json` in the session user's own home on a supervised
host whose agent runs as another OS user than the daemon's — written, renewed and removed as that
user through their supervisor-relayed shell, since the agent cannot read the daemon's copy.
An agent shell reaches it through the per-session `bin/tddy-tools` wrapper on its `PATH` — an
executable (`0755`) POSIX shell script (`<session_dir>/bin/tddy-tools`) that execs the real
`tddy-tools` binary with `--session-file <pointer>`
(`tddy_agent_backend::session_pointer::{write_session_tools_wrapper_on, prepend_path_entry,
SESSION_TOOLS_BIN_SUBDIR}`) — so `tddy-tools submit` works from any cwd with zero `TDDY_*`
variables in the agent's environment.
   It holds the socket (optional: a session with no workflow listener has none), the repository, the
   session directory, the remote tool environment, a `notify` map — the operator-notify session
   (`TDDY_SESSION_ID`, `TDDY_OS_USER`, `TDDY_HOOK_TOKEN`, and `TDDY_DAEMON_URL` or
   `TDDY_DAEMON_SOCKET`) — and its `owner`, the `{pid, host}` of the process serving the session.
   Four writers:
   - the headless workflow backend, `session.json` plus `bin/tddy-tools` in the request's session
     directory (a per-turn scratch directory under the temp dir when the request names none),
     with `<session_dir>/bin` prepended to the child's `PATH`, removed on drop; never in the
     workdir, never git-excluded;
   - the daemon's generic CLI launch, `<session_dir>/session.json` plus `<session_dir>/bin/tddy-tools`
     with `<session_dir>/bin` on the agent's `PATH` at every local start and resume
     (`tddy-agent-launch`'s `cli_session_pointer`, see
     [module layout](../../tddy-agent-launch/docs/module-layout.md#the-cli-spawns)): the managed
     workflow's socket, session directory and repository, and the notify session. Owner-only,
     replaced on resume, removed when the agent exits and when the session is deleted — on this
     host, and under `$HOME/.tddy/sessions/<session_id>/` on an ssh target. A jailed session writes
     none;
   - split sessions, `<session_dir>/context/session.json` plus `<session_dir>/bin/tddy-tools` on
     the split agent's `PATH`, removed with the context;
   - the daemon's coding-agent launcher, `<scratch_dir>/session.json` for a headless conversation
     whose agent's MCP slot is inline (Codex): no socket, the conversation id and the minted
     credential in its `remote` map, passed as `--session-file` in the MCP server's args.

   A pointer whose owner runs on **this** host is checked before it is used (through
   `--session-file`, wherever the wrapper or the registration names it): an owner that is no longer
   running, or a socket path that does not exist, makes it an `UnreadablePointer` naming that cause.
   An owner on another host (an ssh target) is not checked — its pid and socket path are that
   host's — and a pointer without an owner (written before owners were recorded) is used as it is.
   `--socket` is never checked this way: it is the caller's explicit choice.

The answer is a `ResolvedSession { socket: Option<PathBuf>, repo_dir, session_dir, remote, notify, source: SessionSource }`
(`notify` is empty unless a pointer named it).
Errors are `SessionNotFound`:

- **`Nowhere { cwd }`** — none of the three sources names a session.
- **`UnreadablePointer { path, cause }`** — the pointer file passed via `--session-file` cannot be
  used. `UnreadablePointerCause` is `Invalid(reason)` (it is missing, cannot be read, or does not
  parse), `OwnerGone { owner }` (`the session that wrote it (pid <pid> on <host>) is no longer
  running`) or `SocketMissing { socket }` (`the socket it names, <socket>, does not exist`).

## Commands with no session

`submit`, `ask` and `transition` need a session. With none they fail with the `Nowhere` message
(exit 1); a validated submission that reached no session is not a success, and nothing is written
locally in its place (a `branch-review` submission's `review.md` included;
`tddy_workflow_recipes::review::persist_review_md_to_session_dir` stays a library function).

## Adopting the session

`tddy-tools-cli` resolves the session once, in `main`, **before** it builds its async runtime, and
`adopt_session` makes it the process's own environment — `TDDY_SOCKET` (when the session has one),
`TDDY_SESSION_DIR`, `TDDY_REPO_DIR`, the `TDDY_REMOTE_*` pair and the notify session — so the code
that reads those variables (the MCP server's permission relays and path rules, the session tool
client, `tddy-tools notify`, `tddy-tools rename-session`) finds the session whichever source named
it. `session_environment` lists what is set: of a pointer's `notify` map only the five names
`tddy-tools notify` reads
(`session_activity::notify_env`'s) are admitted, so a pointer's `notify` map cannot set `PATH`
or any other variable. Writing the environment happens while the process is still single-threaded. A
`Nowhere` result adopts nothing and leaves each command to report it; an unreadable pointer stops the
process at start-up (`tddy-tools: the session pointer <path> could not be read: …`, exit 1).

`notify` and `rename-session` share `notify_cli::NotifySession` (the session id, OS user and hook
token those five names carry) and its `Transport`, which calls one `activity.ActivityService` method
over the agent-tool socket when one is named, over the daemon URL otherwise, and returns the encoded
answer: `notify` sends `ReportOperatorNotification`, `rename-session` sends `RenameOwnSession` and
prints the name as recorded (`Session renamed: <name>`, or `Session name cleared`). Both refuse
loudly — exit non-zero with the reason — when the environment names no session or the daemon refuses.

The working directory never contributes a session: with no upward walk, the directory a
`tddy-tools` runs from is irrelevant to resolution. A shell-run `tddy-tools` reaches its session
through the per-session `bin/tddy-tools` wrapper on its `PATH`, and an MCP server through its
`--session-file` argument or its session-naming environment.

The agent that ran this `tddy-tools` never had those variables, and a command it runs through the
exec tools (`tddy-tool-engine`'s contained shell) starts with every `TDDY_*` variable removed —
inherited or passed — so an adopted session never leaks into the agent's commands. A `tddy-tools`
such a command runs finds the session through the wrapper, as the agent's own does.

## Tests

`tests/session_source_unit.rs` (`--socket` beats the environment, session-naming environment
variables beat any pointer above the cwd without adopting pointer fields, whitespace-only env vars are
treated as unset, `--session-file` valid/missing/dead-owner paths, nothing anywhere returns
`Nowhere` naming all three sources, a `.tddy/session.json` planted in the worktree or an ancestor
is ignored (`resolve_session_with_file_never_walks_upward_for_a_dot_tddy_session_json`) while the
same file passed as `--session-file` is an error,
`a_pointers_notify_map_sets_only_the_names_tddy_tools_notify_reads`,
`a_pointer_naming_a_missing_socket_is_an_error_but_an_explicit_socket_is_not_prechecked`,
`a_pointer_without_an_owner_still_resolves`,
`a_pointer_owned_on_another_host_is_resolved_without_checking_its_pid_or_socket`);
`tddy-tools-cli/tests/session_source_env.rs` (real `tddy-tools --mcp` handshake with `TDDY_REMOTE_*`
despite a dead-owner ancestor pointer, no adoption of a live ancestor pointer's `TDDY_REPO_DIR`, and
CLI `--session-file` reaching the named session and refusing a missing file);
`tddy-tools-cli/tests/home_session_pointer.rs` (the per-session `bin/tddy-tools` wrapper on `PATH`
reaches the session from any cwd with zero `TDDY_*` env, and a planted `.tddy/session.json` in the
cwd or a parent repo is ignored); `tddy-tools-cli/tests/session_pointer_submit.rs` (a shell-run
`tddy-tools submit` with no `TDDY_*` variable reaches its session through the wrapper);
`tddy-tools-cli/tests/notify_cli_acceptance.rs` (`notify` reads its session from the wrapper when its
environment names none);
`tddy-tools-cli/tests/cli_integration.rs` (`ask_and_submit_with_no_session_anywhere_fail_naming_all_three_sources`)
and `tddy-tools-cli/tests/branch_review_persist_red.rs` (a `branch-review` submit with no session fails and writes
nothing); `tddy-tool-engine/tests/exec_shell_no_tddy_env.rs` (an exec-tool command sees no `TDDY_*`
variable, inherited or passed).
