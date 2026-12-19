# A target session's git key works without the operator's computer

**Status:** Shipped — the `#target-key` stack (PRs #1102, #1103, #1104), the loader's lifetime
(`#key-unlock` 1/7, PR #1187), the connection key (`#key-unlock` 6/7, PR #1195) and the mid-session
unlock with the agent-tool asks (`#key-unlock` 7/7, PR #1196), and the key unlock inside the start
(n125, PR #1255). Feature docs
for the whole feature live here.

## Summary

A session whose agent runs on a **target** — an SSH alias or a Coder workspace the daemon reaches
through a remote shell — usually runs its agent in tmux there, and the tmux session outlives every
connection to it. The session's git over SSH must therefore work without the operator's computer
staying awake.

The daemon asks whether the key the session's git will use is usable on its own, and asks the
session's owner for a locked one when somebody can answer:

- **at every start and every resume**, before anything is cut or re-wired;
- **mid-session**, when the target agent's git loses the key — its lifetime ends, the target
  restarts its agent, someone runs `ssh-add -D` — and the agent's next git command asks through the
  wrapper;
- **for a start or resume an agent tool made**, where nobody sits at a form: the owner of the
  orchestrating session is asked through the inbox instead.

A key that is not usable, and nobody who can be asked, is refused before anything of the start
exists, naming the target, the key and
the fix. Forwarding the operator's own ssh agent into the target is an explicit per-session opt-in,
off by default.

## The key check

- **Which key:** on the target, `ssh -G <git host>` names the identity files ssh would try for the
  project's remote — `github.com` for `git@github.com:org/repo.git`, the host of an `ssh://` URL. An
  `https://` (or local) remote needs no check.
- **Usable without the operator's computer** when either holds:
  - `ssh-keygen -y -P '' -f <key>` succeeds — the key has no passphrase; or
  - the key's fingerprint (from its `.pub`) is listed by an agent on the target.
- **When no identity file exists** on the target, any identity in the target's agent counts: ssh
  offers every agent identity.
- **The target's agent** is found from the target login's own `SSH_AUTH_SOCK` first (a connection
  forwards nothing by default), then the usual well-known sockets:
  `$XDG_RUNTIME_DIR/ssh-agent.socket`, `$XDG_RUNTIME_DIR/gcr/ssh`,
  `$XDG_RUNTIME_DIR/openssh_agent`, `~/.ssh/agent.sock`. The first one `ssh-add -l` reaches wins.
- **A resume runs the check again** — a target whose host restart lost the loaded key is caught
  before the resume re-wires anything.

## The stable agent link

When the check finds an agent on the target, it points `~/.ssh/tddy-agent.sock` at it and refreshes
the link on every start and resume. Everything the session runs on the target gets
`SSH_AUTH_SOCK=$HOME/.ssh/tddy-agent.sock`: the clone, the worktree git commands, the agent and its
tabs. A tmux pane that outlives a connection, or a host agent that restarted on a new path, keeps
working after the next refresh.

A session that forwards the operator's agent instead points a per-session link
`~/.ssh/tddy-agent-<tmux session>.sock` at the forwarded socket on every attach, so a re-attach
repairs a pane whose connection dropped.

## The refusal

A key that cannot work on its own fails the start with `FAILED_PRECONDITION`, before any worktree,
clone or session record exists. The message names the target, the key path and the git host, and
offers only what can be done from tddy:

- start again and answer tddy's passphrase prompt;
- give the key no passphrase;
- start the session with "Forward my SSH agent".

**No refusal suggests `ssh-add`.** Loading a key into the target's agent is tddy's job: the only
thing ever asked of a person is the passphrase, through tddy's own prompt.

## Unlocking a locked key

A key that has a passphrase and is in no agent is asked for when somebody can answer: a start or
resume raises the passphrase prompt, and the answer loads the key into the target's agent with
`ssh-add -t <lifetime>` — the passphrase travelling only on that load's stdin, never in any process
tree. Up to three tries; after a rejection the next prompt says the previous passphrase did not
unlock the key. A daemon with no askpass endpoint, or a caller with no GitHub user, fails fast with
the refusal above. **There is no silent fallback to forwarding.**

**A target with no ssh-agent gets one.** When the key can be asked for and no agent answers on the
target, tddy starts one through the login shell — `ssh-agent -s -a ~/.ssh/agent.sock`, a socket the
agent probe already looks for — records its pid in `~/.ssh/tddy-agent.pid`, and checks the key
again; a stale `~/.ssh/agent.sock` that nothing answers on is removed first. The answered key is
loaded there and `~/.ssh/tddy-agent.sock` points at it. A start that may not ask starts nothing,
and an agent that cannot be started is `UNAVAILABLE`, naming why.

**The wait is a step of the start.** While a start waits for a passphrase it reports a `key_unlock`
start step whose detail says what it waits on — `waiting for the passphrase of ~/.ssh/id_ed25519 on
coder target remote-big` — the daemon log records the prompt when it is raised, the orchestrator's
start status keeps the detail, and the New-session form lists the step. The step ends when the
passphrase is answered.

- **Bounded by the start's deadline.** The prompt waits at most until 30 s before the start's
  deadline (`session_start_timeout`, 600 s by default), so an unanswered prompt fails the start
  `FAILED_PRECONDITION` naming the key and the machine, not with the deadline. A start too close to
  its deadline raises no prompt. A deadline that does expire during the wait names the step and its
  detail: `it was on its key_unlock step: waiting for the passphrase of …`.
- **Ended by the start's cancel.** A cancelled start stops waiting at once and fails naming the key;
  its prompt is withdrawn — no longer answerable, and the inbox shows it cancelled.
- **Asked where its owner looks.** A start an agent tool made — nobody at a form — asks the **owner
  of the orchestrating session**: the prompt belongs to that session, so it reaches that session's
  inbox and a Desktop notification. A form start's prompt belongs to no session and waits up to two
  minutes.

The lifetime is the daemon's `ssh_keys.agent_lifetime_seconds` (eight hours unset): every load,
target or daemon host, runs `ssh-add -t`, so a loaded key stops being offered when its lifetime
ends and the next session asks again.

An unreachable target is `UNAVAILABLE` with the transport's own reason — never a key problem.

## The target agent's git, mid-session

The key is checked at start and resume, but it can leave the target's agent later: the lifetime
ends, the target restarts the agent, someone runs `ssh-add -D`. From then on the target agent's git
asks, instead of failing:

- The target agent's environment routes git's ssh through the wrapper: `GIT_SSH_COMMAND=tddy-tools
  git-ssh` (`tddy-tools` is already on the target). No askpass helper and no token reach the target.
- The `tddy-tools` on a target is the host-launch shim, which hands `git-ssh` to the next `tddy-tools`
  on the target's `PATH` (skipping itself) and fails readably, naming the missing binary, when none is
  installed. A target start of an agent that declares no hooks installs the shim and follows its hook
  log all the same, since every CLI start now carries a hook token.
- The wrapper runs `ssh -o BatchMode=yes` — it never holds a passphrase, and nothing secret crosses
  the ask in either direction.
- With no toolcall socket — the agent runs on a target — the wrapper asks the **session's daemon**
  over the same own-session path `tddy-tools notify` and `rename-session` use: the activity
  service's `SettleOwnSshKey`, carrying the session id, the OS user and the session's `hook_token`,
  so an agent can settle a key for its own session and no other.
- The daemon settles the key **on the target**, exactly as #1104 does at start: the session's
  recorded owner is asked with the context `{session, AgentGit}` and a 10-minute wait, and the
  answer runs `ssh-add -t <lifetime>` on the target. A forwarded-agent session skips the whole
  check — ssh runs on the forwarded agent, and nothing is asked or loaded.
- The outcomes reach the agent as the wrapper's exit: `READY` runs ssh, `REFUSED` carries the
  reason (the key, the host and the fix, never a secret), `EXPIRED` and `CANCELLED` name the
  unanswered or cancelled prompt — and ssh does not run.
- The wrapper prints one line once, half a second in, that it is waiting for the session's owner —
  however long the answer then takes.

## The connection key

The target's git key is not the only ssh the daemon host performs: it also **dials the target
itself** — `ssh -o BatchMode=yes <alias>` for the agent launch, its probes, its tabs and every
command the session runs there. Before a start, a resume or a reconnect opens a plain-ssh target,
the daemon settles the **connection key**: the key ssh would use for the target's alias
(`ssh -G <the shell's connection options> <alias>`), checked **on the daemon host**, as the
session's OS user. The same loader that settles a clone's key and the target's git key does the
checking: a key with no passphrase, or one the OS user's agent already holds, is the answer; a
locked key missing from the agent is asked for and loaded.

- The session's owner is asked, the prompt about this session's connection (`TargetConnection`):
  a form start or resume waits 120 s, a reconnect to a session that still runs 10 minutes.
- The answer loads the key into the OS user's agent with the configured lifetime; the passphrase
  travels on the load's stdin only, and reaches no ssh process.
- The daemon then dials, still in batch mode.
- A start an agent tool made — nobody at a form — asks the orchestrating session's owner through
  the inbox, inside the start's deadline, like the target git key does; a daemon with no askpass
  endpoint or a caller with no GitHub user fails fast without a prompt, naming the key and the
  alias.
- A Coder workspace authenticates through `coder`, not with a key of the daemon host: a Coder
  target is never checked. A session with no target runs on the daemon host itself and has no
  connection key.
- Forwarding the operator's agent does not skip the check: forwarding moves keys **into** the
  target, and the daemon host still needs the connection key to dial out.
- The key is settled before the first thing that dialls runs — a start settles it before the
  target is probed for its agent, a resume before anything is re-wired.

## Forwarding is opt-in

`StartSessionRequest.forward_ssh_agent` (and the matching `StartSession` tool argument) is off by
default and allowed only with a `target`. The choice is saved with the session, beside its target,
and applied again on resume, for tabs and on delete.

- **Off** means: Coder runs without `--forward-agent`; OpenSSH runs with `-o ForwardAgent=no`,
  whatever the caller's `~/.ssh/config` says; the transport client is not given the daemon's
  `SSH_AUTH_SOCK` — so a transport's own config cannot forward the agent behind the session's back.
- **On** means: the key check is skipped; the agent's tmux command refreshes the per-session link at
  every attach; the form warns that git stops working when this computer sleeps (node 2).

## What stays the same

- A session on the daemon's own host, an `ssh_config_host` session (agent local, tools over ssh)
  and a split session are untouched.
- tddy starts no process on a target that outlives the session, and never starts an ssh-agent there.
- The transport's `BatchMode=yes` and its timeouts are unchanged.
- The Hosts screen's agent probe and Add-key flow are for tddy hosts and are unchanged.

## Acceptance criteria

Node 1 (shipped, PR #1102):

- [x] A target start whose key has no passphrase succeeds with forwarding off
- [x] A target start whose key has a passphrase and is already in the target's agent succeeds, and
      `~/.ssh/tddy-agent.sock` points at that agent
- [x] A target start whose key has a passphrase, on a target with no agent, fails
      `FAILED_PRECONDITION` naming the target, the key, the git host and the three fixes, and
      creates nothing (superseded by n125 when the key can be asked for: tddy starts an agent)
- [x] A target start whose key has a passphrase and is not loaded fails naming `ssh-add <key>` on
      the target (superseded for form starts by node 3; by n125, no refusal suggests `ssh-add`)
- [x] An `https://` remote needs no key check
- [x] The identity file checked is the one the target's ssh config names for the git host
- [x] Resume runs the check again
- [x] Coder runs without `--forward-agent`, and OpenSSH runs with `ForwardAgent=no`, unless the
      session opted in; the transport client then carries no daemon `SSH_AUTH_SOCK`
- [x] `forward_ssh_agent` without a `target` is `INVALID_ARGUMENT`
- [x] `forward_ssh_agent` is saved with the session and used again on resume
- [x] The `StartSession` tool accepts `forward_ssh_agent` with a target
- [x] With forwarding on, the tmux command refreshes the per-session link to the forwarded socket on
      each attach

Node 2 (shipped, PR #1103):

- [x] The New-session form offers "Forward my SSH agent" for a derived host, off by default, and
      warns when it is on
- [x] A refused start reads as the daemon's reason, without the RPC code

Node 3 (shipped, PR #1104):

- [x] A form start with a locked key on a target that has an agent asks for the passphrase and loads
      the key into that agent
- [x] A wrong passphrase is asked for again, up to three tries
- [x] A resume from the sessions pane asks the same way
- [x] An agent-tool start is never asked, and fails with the node 1 refusal (superseded by
      `#key-unlock` 7/7: an agent-tool start asks the orchestrating session's owner)

The loader (`#key-unlock` 1/7, PR #1187):

- [x] A target load runs `ssh-add -t <lifetime>` — the configured `ssh_keys.agent_lifetime_seconds`,
      eight hours unset — with the passphrase on the load's stdin only
- [x] The settle is check-ask-load-recheck over the loader in `tddy-ssh-key`, shared with the
      daemon-host clone; an unanswered prompt is `Unanswered`, three wrong passphrases
      `WrongPassphrases`, both naming the key and the fix

The connection key (`#key-unlock` 6/7, PR #1195):

- [x] A form start to a plain-ssh target whose connection key is locked asks the owner once
      (`TargetConnection`, 120 s) and loads the key with the configured lifetime before anything
      dials the target
- [x] A reconnect to a session that still runs asks with the 10-minute wait
- [x] An agent-tool start fails fast, naming the key and the alias; no prompt
      (superseded by `#key-unlock` 7/7: an agent-tool start asks the orchestrating session's owner)
- [x] A connection key already in the agent, or one with no passphrase, raises no prompt
- [x] A Coder target is never checked
- [x] `ssh` to the target keeps `BatchMode=yes`; the passphrase reaches no ssh process

The mid-session unlock and the agent-tool asks (`#key-unlock` 7/7, PR #1196):

- [x] A target agent's environment routes git's ssh through the wrapper
      (`GIT_SSH_COMMAND=tddy-tools git-ssh`); no askpass and no token are on the target
- [x] A target agent's git with the key gone from the target's agent asks the owner
      (`AgentGit`, 10 minutes), loads the key on the target with the configured lifetime, and the
      git command completes
- [x] A forwarded-agent session's wrapper never asks: ssh runs on the forwarded agent, and nothing
      runs on the target
- [x] A cancelled prompt fails the target agent's git at once, and nothing is loaded
- [x] An agent on a target settles its own session's key through the host, authenticated by the
      session's hook token exactly as `rename-session` is; a wrong token is refused and the host is
      never asked
- [x] A refusal reaches the agent with its reason, and ssh does not run
- [x] An agent-tool start asks the owner of the orchestrating session through the inbox
      (`MidSession`), and proceeds when it is answered
- [~] An agent-tool resume does the same — **deferred**: the rule lives in
      `opencode_cli_spawn/resume.rs`, whose split is recorded in
      `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md`;
      the edit lands after that split

The key unlock inside the start (n125, PR #1255):

- [x] An agent tool's start whose key nobody unlocks fails `FAILED_PRECONDITION` naming the key and
      the machine, before its deadline
- [x] A start waiting on a passphrase reports the `key_unlock` step naming the key it waits on
- [x] A start whose deadline expires during the wait names the `key_unlock` step and the key
- [x] A cancelled start stops waiting at once, and its prompt is withdrawn (resolved cancelled)
- [x] An agent tool's start ties its prompt to the orchestrating session; a form start to none
- [x] An answered passphrase is loaded into the target's agent and the settle completes
- [x] A target with no agent gets one started by tddy, and the answered key is loaded into it;
      a start that may not ask starts nothing
- [x] No key refusal suggests `ssh-add`, and every one names the key
- [x] The orchestrator's start status keeps the step's detail; the New-session form shows it

## References

- [Cloning over SSH: the key is loaded into the agent before the clone](clone-ssh-passphrase.md) —
  the same loader, prompt dialog and prompt feed; the clone is the daemon-host caller
- [New-session form](../../web/create-session-package.md) — node 2 adds the forwarding checkbox
- [Hosts screen](../../web/hosts-screen.md) — derived hosts (SSH aliases, Coder workspaces) are the
  targets offered
- PR #1068: `fix(remote-shell): forward the ssh agent into coder-target sessions`
