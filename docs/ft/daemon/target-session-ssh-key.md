# A target session's git key works without the operator's computer

**Status:** Shipped — the `#target-key` stack (PRs #1102, #1103, #1104), the loader's lifetime
(`#key-unlock` 1/7, PR #1187) and the connection key (`#key-unlock` 6/7, PR #1195). Feature docs
for the whole feature live here.

## Summary

A session whose agent runs on a **target** — an SSH alias or a Coder workspace the daemon reaches
through a remote shell — usually runs its agent in tmux there, and the tmux session outlives every
connection to it. The session's git over SSH must therefore work without the operator's computer
staying awake.

At every start and every resume, the daemon asks the target whether the key its git will use is
usable on its own:

- the key has no passphrase, or
- it is already loaded in an ssh-agent that lives **on the target**.

A key that is not is refused before anything of the start exists, naming the target, the key and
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

A key that would need the operator's machine fails the start with `FAILED_PRECONDITION`, before any
worktree, clone or session record exists. The message names the target, the key path, the git host
and the fixes:

- run an ssh-agent at login on the target (`systemctl --user enable --now ssh-agent.socket`, or a
  profile line);
- remove the key's passphrase;
- start the session with "Forward my SSH agent".

A key that has a passphrase and is not loaded into an existing target agent is asked for when
somebody can answer: a start or resume from the form raises the passphrase prompt, and the answer
loads the key into the target's agent with `ssh-add -t <lifetime>` — the passphrase travelling only
on that load's stdin, never in any process tree. Up to three tries; after a rejection the next
prompt says the previous passphrase did not unlock the key. A start an agent tool made — nobody at a
form — fails fast, naming the key and `ssh-add <key>` on the target as the fix. **There is no silent
fallback to forwarding.**

The lifetime is the daemon's `ssh_keys.agent_lifetime_seconds` (eight hours unset): every load,
target or daemon host, runs `ssh-add -t`, so a loaded key stops being offered when its lifetime
ends and the next session asks again.

An unreachable target is `UNAVAILABLE` with the transport's own reason — never a key problem.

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
- A start an agent tool made — nobody at a form — fails fast without a prompt, naming the key,
  the alias and `ssh-add <key>` on the daemon host as the fix.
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
      creates nothing
- [x] A target start whose key has a passphrase and is not loaded fails naming `ssh-add <key>` on
      the target (superseded for form starts by node 3)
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
- [x] An agent-tool start is never asked, and fails with the node 1 refusal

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
- [x] An agent-tool start fails fast, naming the key, the alias and `ssh-add <key>`; no prompt
- [x] A connection key already in the agent, or one with no passphrase, raises no prompt
- [x] A Coder target is never checked
- [x] `ssh` to the target keeps `BatchMode=yes`; the passphrase reaches no ssh process

## References

- [Cloning over SSH: the key is loaded into the agent before the clone](clone-ssh-passphrase.md) —
  the same loader, prompt dialog and prompt feed; the clone is the daemon-host caller
- [New-session form](../../web/create-session-package.md) — node 2 adds the forwarding checkbox
- [Hosts screen](../../web/hosts-screen.md) — derived hosts (SSH aliases, Coder workspaces) are the
  targets offered
- PR #1068: `fix(remote-shell): forward the ssh agent into coder-target sessions`
