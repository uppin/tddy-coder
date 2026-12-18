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
takes the first of four sources that names a session (`resolve_current_session_with_file(socket,
session_file)` applies it to this process's cwd and environment; `resolve_session` and
`resolve_current_session` delegate with `None` for the session file):

1. **`--socket <path>`** — an explicit socket on the command line (`SessionSource::Arg`). Not
   pre-checked on disk.
2. **`--session-file <path>`** — an explicit path to a session pointer file, read directly via
   `tddy_agent_backend::session_pointer::read_session_pointer` without walking ancestor directories
   (`SessionSource::PointerFile(path)`). A missing file is `UnreadablePointer { path, cause:
   Invalid(...) }`; invalid JSON, a dead owner on this host (`OwnerGone`), or a missing socket
   (`SocketMissing`) is also `UnreadablePointer`, never silently skipped.
3. **Session-naming environment variables** (`SessionSource::Env`) — `TDDY_REMOTE_SESSION_ID`,
   `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, or `TDDY_SOCKET`,
   ignoring values that are empty after trimming. When any is set, resolution returns immediately
   without touching the filesystem; it populates `socket` from `TDDY_SOCKET` and `session_dir` from
   `TDDY_SESSION_DIR` when non-empty after trimming, leaving `repo_dir: None`, `remote` empty, and
   `notify` empty so `adopt_session` never imports a foreign pointer's fields.
4. **The session pointer** — the nearest `.tddy/session.json` at or above the cwd
   (`tddy_agent_backend::session_pointer::SessionPointer`, see
   [tddy-agent-backend architecture § Backend](../../tddy-agent-backend/docs/architecture.md#backend-backend), *Session pointer and turn files*).
   It holds the socket (optional: a session with no workflow listener has none), the repository, the
   session directory, the remote tool environment, a `notify` map — the operator-notify session
   (`TDDY_SESSION_ID`, `TDDY_OS_USER`, `TDDY_HOOK_TOKEN`, and `TDDY_DAEMON_URL` or
   `TDDY_DAEMON_SOCKET`) — and its `owner`, the `{pid, host}` of the process serving the session.
   Three writers:
   - the headless workflow backend, in the agent's working directory before each turn, removed when
     the turn ends; it does not overwrite a pointer a live owner holds for another session;
   - the daemon's generic CLI launch, in the session's worktree at every start and resume
     (`tddy-agent-launch`'s `cli_session_pointer`, see
     [module layout](../../tddy-agent-launch/docs/module-layout.md#the-cli-spawns)): the managed
     workflow's socket, session directory and repository, and the notify session. Owner-only, kept out
     of git through the checkout's `info/exclude`, replaced on resume, removed when the agent exits
     and when the session is deleted — on this host, and on an ssh target through one bounded ssh
     command each. A jailed session writes none;
   - the daemon's coding-agent launcher, in a headless conversation's directory when the agent's MCP
     slot is inline (Codex): no socket, the conversation id and the minted credential in its `remote`
     map. The conversation's tool server is started in that directory (the registration's `cwd`), so
     it finds the pointer there.

   A pointer whose owner runs on **this** host is checked before it is used (both for
   `--session-file` and for the upward walk): an owner that is no longer running, or a socket path
   that does not exist, makes it an `UnreadablePointer` naming that cause. An owner on another host
   (an ssh target) is not checked — its pid and socket path are that host's — and a pointer without
   an owner (written before owners were recorded) is used as it is. `--socket` is never checked this
   way: it is the caller's explicit choice.

The answer is a `ResolvedSession { socket: Option<PathBuf>, repo_dir, session_dir, remote, notify, source: SessionSource }`
(`notify` is empty unless a pointer named it).
Errors are `SessionNotFound`:

- **`Nowhere { cwd }`** — none of the four sources names a session.
- **`UnreadablePointer { path, cause }`** — a pointer file cannot be used (either passed via
  `--session-file`, or found by the upward walk when no session-naming environment variable is set).
  `UnreadablePointerCause` is `Invalid(reason)` (it is missing for `--session-file`, cannot be read,
  or does not parse), `OwnerGone { owner }` (`the session that wrote it (pid <pid> on <host>) is no
  longer running`) or `SocketMissing { socket }` (`the socket it names, <socket>, does not exist`).
  An unreadable pointer is never skipped for a pointer further up.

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
(`session_activity::notify_env`'s) are admitted, so a pointer found by walking up from the cwd cannot
set `PATH` or any other variable. Writing the environment happens while the process is still single-threaded. A
`Nowhere` result adopts nothing and leaves each command to report it; an unreadable pointer stops the
process at start-up (`tddy-tools: the session pointer <path> could not be read: …`, exit 1).

`notify` and `rename-session` share `notify_cli::NotifySession` (the session id, OS user and hook
token those five names carry) and its `Transport`, which calls one `activity.ActivityService` method
over the agent-tool socket when one is named, over the daemon URL otherwise, and returns the encoded
answer: `notify` sends `ReportOperatorNotification`, `rename-session` sends `RenameOwnSession` and
prints the name as recorded (`Session renamed: <name>`, or `Session name cleared`). Both refuse
loudly — exit non-zero with the reason — when the environment names no session or the daemon refuses.

A checkout that is itself a tddy session's worktree has a pointer of its own above every directory
under it. A test that runs the `tddy-tools` binary to exercise a fake daemon therefore runs it from a
directory outside the checkout (`std::env::temp_dir()`); run from inside, the binary adopts that
pointer and reaches the session's real daemon instead.

The agent that ran this `tddy-tools` never had those variables, and a command it runs through the
exec tools (`tddy-tool-engine`'s contained shell) starts with every `TDDY_*` variable removed —
inherited or passed — so an adopted session never leaks into the agent's commands. A `tddy-tools`
such a command runs finds the session through the pointer, as the agent's own does.

## Tests

`tests/session_source_unit.rs` (`--socket` beats the pointer and the environment, session-naming
environment variables beat the pointer without adopting pointer fields, whitespace-only env vars are
treated as unset, `--session-file` valid/missing/dead-owner paths, nothing anywhere returns
`Nowhere`, an unparsable or dead-owner pointer is an error when no session environment is set,
`a_pointers_notify_map_sets_only_the_names_tddy_tools_notify_reads`,
`a_pointer_naming_a_missing_socket_is_an_error_but_an_explicit_socket_is_not_prechecked`,
`a_pointer_without_an_owner_still_resolves`,
`a_pointer_owned_on_another_host_is_resolved_without_checking_its_pid_or_socket`);
`tddy-tools-cli/tests/session_source_env.rs` (real `tddy-tools --mcp` handshake with `TDDY_REMOTE_*`
despite a dead-owner ancestor pointer, no adoption of a live ancestor pointer's `TDDY_REPO_DIR`, and
CLI `--session-file` reaching the named session and refusing a missing file); `tddy-tools-cli/tests/session_pointer_submit.rs` (a shell-run
`tddy-tools submit` with no `TDDY_*` variable reaches its session through the pointer);
`tddy-tools-cli/tests/notify_cli_acceptance.rs` (`notify_reads_its_session_from_the_pointer_when_its_environment_names_none`);
`tddy-tools-cli/tests/cli_integration.rs` (`ask_and_submit_with_no_session_anywhere_fail_naming_all_three_sources`)
and `tddy-tools-cli/tests/branch_review_persist_red.rs` (a `branch-review` submit with no session fails and writes
nothing); `tddy-tool-engine/tests/exec_shell_no_tddy_env.rs` (an exec-tool command sees no `TDDY_*`
variable, inherited or passed).
