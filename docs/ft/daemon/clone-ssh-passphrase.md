# Cloning over SSH: the key is loaded into the agent before the clone

**Status:** Current

## Summary

A clone the daemon runs over SSH, as the OS user a session belongs to, never handles the key's
passphrase itself. Before the clone, the daemon settles the key the remote's ssh would use: it asks
whether that key already works on its own — it opens with no passphrase, or the OS user's own
ssh-agent holds it — and when it does not, asks the operator who started the session for the
passphrase as the same dialog the Hosts screen uses
([loading a key into a host's ssh-agent](../web/hosts-screen-add-key.md)). The answer is encrypted in
the browser under the host's public key and decrypted only by the daemon. The daemon then loads the
key into that OS user's own ssh-agent with `ssh-add -t <lifetime>`, run as that OS user, the
passphrase travelling only on the load's stdin. Only then does the clone run, in batch mode: its ssh
asks nobody, finds the key in the agent, and is handed no passphrase, no askpass helper and no token.

Every other reason an SSH clone cannot proceed — an untrusted host, a key the server refuses, an
unreachable network — ends the clone within seconds with the cause in its error.

## What an operator sees

1. They start a session in a project the target host does not have yet. The form shows its usual
   starting state.
2. When the key ssh would use has a passphrase and no agent holds it, the passphrase dialog opens
   over the form, naming the key (on the machine it lives on). For the serving daemon's own prompt
   it answers through that daemon's prompt store, with no fingerprint check; for a peer's prompt it
   carries the host's key fingerprint for verification as before.
3. They type the passphrase. The key is loaded into the agent, the clone completes, and the session
   starts. A dialog on the store closes when its prompt resolves elsewhere, and a dismissal
   declines it, stopping the wait at once.

On a split session (the codebase placed on another daemon) the dialog is the codebase host's, because
that host does the cloning.

A wrong passphrase is asked for again, saying so, up to three times; the third failure fails the
start naming the key. A passphrase that unlocked the key once is not asked for again while it stays
in the agent — by default eight hours (see `ssh_keys.agent_lifetime_seconds` below).

## How a start settles its key

1. The start asks `ssh -G <host>` (run as the OS user, through the login shell) which identity files
   its ssh would try, and checks each: `ssh-keygen -y -P ''` tells a passphraseless key from a
   locked one, and a locked key's `.pub` fingerprint is looked for in the agent's
   `ssh-add -l -E sha256` output.
2. A key that opens on its own, or whose fingerprint the agent already holds, is the answer — nobody
   is asked and nothing is loaded.
3. A locked key missing from the agent is asked for: the daemon raises the host prompt for the GitHub
   user whose session started the clone and waits for the answer — handed over in plaintext through
   its own prompt store, or, for a peer's prompt, arriving encrypted and decrypted as before.
4. The daemon runs `ssh-add -t <lifetime> <key>` as that OS user, with `SSH_ASKPASS` pointed at the
   stdin relay (`tddy-askpass` on the daemon host; a written helper in the login's `~/.ssh` on a
   target) and the passphrase written to the load's stdin. The passphrase never reaches any ssh or
   git process, and no process the clone starts holds anything that could ask for one.
5. The key is checked again, and the clone runs with `GIT_SSH_COMMAND` carrying `BatchMode=yes` and
   the agent's socket — and nothing else.

## An agent's own git

A session's coding agent runs `git fetch`, `git pull` and `git push` in its worktree on the daemon
host. Its git reaches ssh through the `tddy-tools git-ssh` wrapper (`GIT_SSH_COMMAND`), which asks
the session's host to settle the key before ssh runs — the same check, prompt and load as a start
clone, with the mid-session wait instead of the start's 120 seconds, and the prompt naming the
session and the agent's git.

- The request travels over the session's own toolcall channel (`ssh-key`, the sibling of
  `github-token`). It names only the destination — the host, and the options git gave its ssh; the
  answer says only whether ssh may run: `ready`, `refused` with the host's own reason, `expired`,
  `cancelled`. No passphrase and no answerable token crosses it in either direction, and the agent's
  processes can neither answer nor read the prompt.
- While the host waits for the operator, the wrapper prints one line to stderr, once, past a short
  grace: `tddy: waiting for the session's owner to unlock the SSH key for <host> (see the session's
  inbox)`. The wrapper knows neither the owner nor the key — only the host it asked about — so the
  line names the host and the inbox. A key that answers inside the grace prints nothing.
- The prompt waits ten minutes, names the session and the agent's git, and reaches the owner's
  inbox and Desktop (see [session notifications](session-notifications.md)). On the answer the key
  is loaded into the OS user's agent for the configured lifetime, and the git command proceeds.
- Cancel or expiry fails the git at once, naming the host and how to retry. ssh never runs without
  an answer.
- With no session to ask (no toolcall socket), the wrapper fails at once, readably, and never
  prompts.
- git runs its `GIT_SSH_COMMAND` once with `-G` before connecting, to tell the openssh variant from
  `simple` (an unrecognised wrapper name would otherwise lose a ported `ssh://` URL's port). The
  wrapper answers that probe by running ssh itself and asks nothing for it: a config query connects
  to nothing and needs no key.

An HTTPS remote never reaches the wrapper: git invokes `GIT_SSH_COMMAND` only for SSH remotes. A
sandboxed session's agent reaches the same handler through its host-side relay.

**Local and orchestrated sessions.** A session with no toolcall socket — an orchestrated worker, or any
unmanaged local CLI session, whatever its agent (`claude-cli`, `codex-cli`, `opencode-cli`,
`antigravity-cli`, ...) — asks the session's daemon through the own-session `SettleOwnSshKey` call, the
path a target's agent already uses:

- Every CLI start and resume records the session's `owner_subject` (a resume backfills it from its
  caller; a spawned child records its owner's), because the owner is who is asked.
- Every CLI agent is given a `hook_token` and the daemon's coordinates in its session pointer, whether or
  not it can send operator notifications; the call is authenticated by that token and refused without a
  matching one. `notify` and `rename-session` still need the notify capability.
- A session on the daemon host (no target) is settled there, as the OS user, in that user's agent. A
  session on a target is settled on the target, as before.
- When the key sits in an agent on the daemon host, the answer names that agent's socket and the wrapper
  runs ssh with it as `SSH_AUTH_SOCK`, so an agent environment with no `SSH_AUTH_SOCK` (a supervised
  daemon's) still reaches the key. A passphraseless key, a forwarded agent and a target session answer no
  socket and ssh keeps its environment.

## The daemon's own git

Several git operations over SSH are run by the daemon itself, not by a session's agent, and each of
them settles the remote's key first, through the host's key gate — the same check, prompt and load
as a start clone, as the operation's OS user:

- **A worktree's push and pull, and its sync-state read** (the inspector's Worktree tab):
  `PushWorktree` asks about a push, `PullWorktree` and the sync-state read about a fetch — each
  caller asked with the mid-session wait, the prompt naming the session and the operation. The
  remote whose key is settled is the one the branch's upstream tracks, or the publish remote when
  the branch is unpublished; its destination is the remote's configured URL — before any `insteadOf`
  rewrite — with the port the URL carries as `-p`. A remote not reached over SSH (a local path, a
  `https://` URL) settles nothing and asks nobody.
- **Adding a project to a host** (`AddProjectToHost`, and `CreateProject`'s clone): the caller is
  asked with the at-start wait (120 s), no session in the prompt — the operator is at the form. The
  clone then runs in batch mode, with the configured `git.ssh_command`'s options kept
  (`batch_mode_ssh_command`): a key that is still not usable fails the clone at once instead of
  prompting.
- **The work-queue git tools' fetch**: a rebase, propagation or landing fetches the project's
  remote first, and that fetch settles the key, asking the calling session's owner with the
  mid-session wait — the same fetch the engines run before they rebase.

With nobody to ask — a schedule firing in the background, no caller to answer — the fetch fails at
once, readably, naming the key and the host, and raises no prompt. Cancel or expiry
fails the operation the same way.
- **The GitHub reads behind the git tools settle the vault the same way.** A work-item git tool
  and a work-queue tool reach GitHub as the project's vault account, so before they read they
  settle the calling session's owner's vault: a locked one raises a vault passphrase prompt in
  that session's inbox — naming the session and the operation — and waits up to ten minutes. A
  background caller never asks and stays refused while the vault is locked.

Every settled remote operation runs through the bounded runner: its own session with no
controlling terminal, null stdin, batch-mode ssh on every path, and the child killed with its
process group when it outlives `git.network_timeout_secs` (default 300 s) — the failure names
the bound. The work queue's own fetches (the commit-flow read, the pull/rebase single-ref
fetch) run through the same runner. The chain-base resolution the daemon runs inside async handlers
(`ResolveWorkItemBase`, the start path's local stack-parent resolution) awaits it on the
blocking pool, never on an async worker.

## When the start cannot settle the key

No refusal suggests running `ssh-add` by hand: each names the key and offers what can be done from
tddy — start again and answer the passphrase prompt, give the key no passphrase, or forward the
operator's agent. While a start waits for a passphrase it reports a `key_unlock` start step naming
the key, and its cancel ends the wait at once and withdraws the prompt (see
[target-session-ssh-key.md § Unlocking a locked key](target-session-ssh-key.md#unlocking-a-locked-key)).

| Situation | What happens |
|---|---|
| The OS user has no reachable ssh-agent, and the key has a passphrase | The start fails before any clone, naming the key and the missing agent. A key with no passphrase settles and the clone proceeds. A lookup that could not be made is reported as that, not as a missing agent. |
| A start made by an agent tool, a daemon with no prompt asker, or a caller with no GitHub user | Nobody can be asked: the key is checked and a locked one missing from the agent fails the start, naming the key. |
| The operator never answers | The prompt expires after its 120-second lifetime — never later than 30 s before the start's deadline — and the start fails, naming the key and the fix. |
| A facilitator clone (the project is fetched from another daemon) | No SSH key is involved on the owning daemon, so none of this applies. |
| An HTTPS remote | No key is settled. |

No ssh-agent is ever started by the daemon.

## Host requirements

- A running ssh-agent for the OS user, reachable at the places the Hosts screen already looks for it
  (the daemon's own `SSH_AUTH_SOCK` for its own user, `/run/user/<uid>/ssh-agent.socket`,
  `/run/user/<uid>/gnupg/S.gpg-agent.ssh`, `/run/user/<uid>/keyring/ssh`,
  `/run/user/<uid>/gcr/ssh`, `/run/user/<uid>/openssh_agent`). On a supervised host the daemon
  discovers that agent and lists its keys as the OS user through the supervisor-brokered probe, so a
  `0700` `/run/user/<uid>` directory never hides a running agent.
- The `tddy-askpass` stdin relay beside `tddy-daemon` (shipped by `./install`, `./release` and
  `./publish.sh`). It prints the one line it reads from its stdin — the passphrase the loader wrote
  — and relays `ssh-add`'s question to stderr; it opens no connection.
- `ssh-add` and `ssh-keygen` under the supervisor's `exec_roots` on a supervised host, beside the
  installed binaries (`./install` renders the resolved files).
- Nothing else in `supervisor.yaml` for the clone's environment: the variables a settled clone sets
  (`GIT_SSH_COMMAND`, `GIT_TERMINAL_PROMPT`, `SSH_AUTH_SOCK`) pass whole under its one env rule,
  which refuses only loader variables.
- The host's `github.com` (or other forge) host key in the OS user's `known_hosts`. Batch mode makes
  ssh fail "Host key verification failed" at once rather than ask.

## The lifetime

`ssh_keys.agent_lifetime_seconds` in `daemon.yaml` — how long a key the daemon loaded stays in the
agent before the operator is asked again, in whole seconds. Absent means 28800 (eight hours); a
value that is not a whole number of seconds fails the config load, naming the setting. Target
sessions' keys are loaded with the same lifetime.

## What the daemon guarantees

- **No plaintext and no answerable token in any process tree.** The passphrase exists decrypted in
  the daemon only between the decrypt and the load's stdin, is zeroed afterwards, and prints as
  `Passphrase(<redacted>)`. Nothing the clone's ssh or git runs carries a helper, a token or an
  askpass variable.
- **A prompt belongs to one operator.** It is shown only to the GitHub user whose session started the
  clone, and only that user can answer it.
- **The load runs as the key's OS user.** On the daemon host through the spawn backend the daemon
  already uses (the forked spawn worker, or the supervisor's relayed spawn — the tool must sit under
  `exec_roots`); on a target through that target's own shell. Nothing runs as the daemon's own user.
- **A forwarded start is not abandoned while someone types.** A `StartSession` forwarded to a peer has no
  overall deadline: it rides a streamed forward, and the peer sends a keep-alive event every 5 seconds for
  the whole life of the start — provisioning, a passphrase prompt, the worktree cut — so the relay's
  30-second per-frame idle timeout only ends a start whose peer has gone silent.

## Acceptance criteria

- [x] A protected key missing from the agent is asked for once, loaded with `ssh-add -t` as the OS user, and
      the clone completes in the same attempt.
- [x] The clone's environment carries no `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE`, `TDDY_ASKPASS_URL` or
      `TDDY_ASKPASS_TOKEN`, and its ssh runs with `BatchMode=yes`.
- [x] A key with no passphrase, or already in the agent, is cloned without any prompt.
- [x] A wrong passphrase is asked again, saying so, up to three times; the third failure fails the start
      naming the key; the passphrase is in no log, error or response.
- [x] An unanswered `AtStart` prompt expires after 120 s and fails the start readably; a `MidSession`
      prompt is issued with a 10-minute expiry.
- [x] No reachable agent fails the start without a prompt, naming the missing agent.
- [x] `ssh_keys.agent_lifetime_seconds` defaults to 8 h and reaches target loads too (`ssh-add -t` on the
      target).
- [x] `tddy-askpass` prints its stdin line, relays its argument to stderr, and opens no connection.
- [x] The loopback askpass listener is no longer bound by the daemon.
- [x] A host-key question is refused by batch mode and the clone fails within seconds; a key the server
      refuses fails with `Permission denied (publickey)`; an unreachable host fails within
      `ConnectTimeout` (15 seconds by default) naming the cause.
- [x] A forwarded start, unary or streamed, has no overall deadline: the peer's keep-alives keep it open,
      and only 30 seconds of peer silence ends it.
- [x] The create-session form shows the dialog while a start waits, encrypts under the host's pinned key,
      follows the codebase host on a split start, and clears when answered, cancelled or ended.
- [x] A local CLI session, including an orchestrated worker with no `TDDY_SOCKET` and no `SSH_AUTH_SOCK`,
      records its owner at start, resume and as a spawned child, settles its key through
      `SettleOwnSshKey` on the daemon host, and its ssh runs with the answered `agent_socket`.
- [x] A CLI agent without the notify capability is given a hook token and own-session credentials on start
      and resume; a wrong or missing token is still refused.
- [x] `tddy-tools git-ssh` exports the answer's `agent_socket` as `SSH_AUTH_SOCK` and leaves it alone when
      the answer carries none.
- [x] The target shim delegates `git-ssh` to the next `tddy-tools` on `PATH` and fails readably when none
      is installed.

## Known limits

- A session started before the own-session credentials existed, by an agent without the notify
  capability, recorded no `hook_token`; a resume reuses only a recorded token, so that session cannot
  settle a key until it is restarted. See
  [the deferred entry](../../dev/todo/2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md).
- The relayed forward and the keep-alive are pinned over a scripted in-memory peer on a paused clock; no test
  drives a forward over a real LiveKit room.
- On a supervised host the load runs through the supervisor's relayed spawn, whose relay carries stdout and
  stdin but not the child's stderr: a failed load is reported without `ssh-add`'s own words, and the
  wrong-passphrase retry cannot classify what it was told. See
  [the deferred verification entry](../../dev/todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md).
- A same-UID process on the machine can inspect `ssh-add`'s memory or read the agent. The daemon's guarantee
  covers its own interfaces only.
- The worktree sync's own git (the fetch inside a sync-state read, the pull and the push) runs with
  the key settled but not in batch mode — the sync's git helpers predate the key gate and carry no
  `GIT_SSH_COMMAND`; after a settle the key is in the agent and ssh asks nobody, and stdin is closed,
  so a host-key question fails rather than hangs. A schedule armed through the work-queue tool fires
  its fetch without settling (the gate cannot reach that port without growing a recorded oversized
  file) —
  [the deferred entry](../../dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md).

## Out of scope

Starting or owning an ssh-agent. Answering host-key confirmations. Prompting for HTTPS credentials.
Storing a passphrase. Any ssh authentication method other than a key passphrase.

## Related

- [Loading a key into a host's ssh-agent](../web/hosts-screen-add-key.md) — the prompt channel, the
  encryption and the key-continuity check this feature reuses
- [A target session's git key](target-session-ssh-key.md) — the same loader, run on a target
- [Project concept](project-concept.md) — where a clone happens
- [Remote git repo](remote-git-repo.md) — the facilitator clone, which uses no SSH key on the owning daemon
- [Supervisor](../supervisor/tddy-supervisor.md) — the one environment rule and `exec_roots`
- Dev: [`packages/tddy-askpass/README.md`](../../../packages/tddy-askpass/README.md),
  [`packages/tddy-host-service/docs/clone-askpass.md`](../../../packages/tddy-host-service/docs/clone-askpass.md),
  [`packages/tddy-spawn/docs/clone-ssh-environment.md`](../../../packages/tddy-spawn/docs/clone-ssh-environment.md),
  [`packages/tddy-ssh-key/`](../../../tddy-ssh-key/) — the loader
