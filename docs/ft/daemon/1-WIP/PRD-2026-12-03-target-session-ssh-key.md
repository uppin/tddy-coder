# A target session's git key works without the operator's computer - PRD

**Date**: 2026-12-03
**PRD Type**: Enhancement
**Stack**: `#target-key` — 3 nodes, one linear `gh stack`: #1102 (`fix/remote-session-ssh-key-resolution`)
→ `feature/target-key/forward-agent-checkbox` → `feature/target-key/key-passphrase`.

## Affected Features

- **Primary feature:** target sessions — an agent run on an SSH alias or a Coder workspace. There is
  no standing feature doc for them yet. PRD-2026-11-15 (`remote-shell-ssh-agent-launch`) was wrapped
  into package docs only: `packages/tddy-agent-launch/docs/`, `packages/tddy-remote-shell/docs/`.
  **This PRD's wrap creates `docs/ft/daemon/target-session-ssh-key.md`.**
- **Related:** [Cloning over SSH: asking for a key passphrase](../clone-ssh-passphrase.md) — node 3
  reuses its passphrase dialog and prompt feed, but for a key on the target, not on a tddy host.
- **Related:** [New-session form](../../web/create-session-package.md) — node 2 adds the
  forwarding checkbox there.
- **Related:** [Hosts screen](../../web/hosts-screen.md) — derived hosts (SSH aliases, Coder
  workspaces) are the targets offered.

## Summary

A session whose agent runs on a target (an SSH alias or a Coder workspace, usually in tmux) must
keep its git-over-SSH working after the operator's computer closes. At session start and at every
resume, the daemon checks on the target that the key git will use is usable **without** the
operator's computer:

- the key has no passphrase, or
- it is already loaded in an ssh-agent **on the target**.

If the key has a passphrase and the target has an agent without it, the operator is asked for the
passphrase in the UI and the key is loaded into that agent (node 3). If the key has a passphrase
and the target runs no agent, the start fails with an error that names the host, the key and the fix.

Forwarding the operator's own ssh agent becomes an explicit per-session opt-in. It is off by default.

## Background

Today a Coder target always runs under `coder ssh --forward-agent` (#1068). An SSH target forwards
whenever the operator's `~/.ssh/config` says `ForwardAgent yes`. The daemon passes its own
`SSH_AUTH_SOCK` to the transport client, and the agent inherits the forwarded socket. That socket
lives only as long as the one connection.

When the computer sleeps or the network drops, the connection ends and the socket is removed.
The tmux session outlives it, and so does the agent in it. From then on every `git push` and
`git fetch` the agent runs fails with `Permission denied (publickey)`. Re-attaching does not repair
a pane that is already running, because tmux refreshes only the session environment, for new panes.

## Proposed Changes

### What's Changing

1. **Key check at start and resume** (node 1)
   - **Which key:** on the target, `ssh -G <git host>` names the identity files ssh would try for
     the project's remote, for example `github.com` from `git@github.com:org/repo.git`. The check
     looks at the ones that exist. An `https://` remote needs no check.
   - **Usable without the operator's computer** when either holds:
     - `ssh-keygen -y -P '' -f <key>` succeeds (the key has no passphrase), or
     - the key's fingerprint, from its `.pub`, is listed by an agent that lives on the target.
   - **When no identity file exists**, any identity in the target's agent counts, because ssh offers
     every agent identity.
   - **The host agent** is found on the target, never through forwarding, from:
     - the target login's own `SSH_AUTH_SOCK` (the connection forwards nothing by default), and
     - the usual well-known sockets: `$XDG_RUNTIME_DIR/ssh-agent.socket`, `$XDG_RUNTIME_DIR/gcr/ssh`,
       `$XDG_RUNTIME_DIR/openssh_agent`, `~/.ssh/agent.sock`.
   - **Every start and every resume** runs the check. A resume after a host restart that lost the
     loaded key is therefore caught.
2. **A stable socket path on the target** (node 1)
   - When the check finds a host agent, it points `~/.ssh/tddy-agent.sock` at it. It refreshes the
     link on every start and resume.
   - Everything the session runs there gets `SSH_AUTH_SOCK=$HOME/.ssh/tddy-agent.sock`: the clone,
     the worktree git commands, the agent and its tabs.
   - A tmux pane that outlives a connection, or a host agent that restarted on a new path, keeps
     working after the next refresh.
3. **A clear refusal** (node 1)
   - A key that has a passphrase on a target with **no** agent fails the start, before anything is
     created, with `FAILED_PRECONDITION`. The message names the target, the key path, the git host
     and the fixes:
     - run an ssh-agent at login (`systemctl --user enable --now ssh-agent.socket`, or a profile line);
     - remove the key's passphrase;
     - start the session with "Forward my SSH agent".
   - A key that has a passphrase and is not loaded into an existing target agent also fails in node 1,
     naming `ssh-add <key>` on the target as the fix. Node 3 replaces this failure with a passphrase
     prompt for starts from the New-session form.
   - **No silent fallback to forwarding.**
4. **Forwarding is opt-in** (node 1: daemon and tools; node 2: UI)
   - `StartSessionRequest.forward_ssh_agent` and the matching `StartSession` tool argument are
     **off by default**, and allowed only with a `target`.
   - The choice is saved with the session, beside its target, and applied again on resume, for tabs
     and on delete.
   - **Off** means:
     - Coder runs without `--forward-agent`;
     - OpenSSH runs with `-o ForwardAgent=no`, whatever `~/.ssh/config` says;
     - the transport client is not given the daemon's `SSH_AUTH_SOCK`.
   - **On** means forwarding for the agent's connection:
     - the key check is skipped;
     - the agent's tmux command points a per-session link `~/.ssh/tddy-agent-<tmux session>.sock` at
       the forwarded socket on every attach, so a re-attach repairs it;
     - the form warns that git stops working when this computer sleeps (node 2).
5. **The passphrase prompt** (node 3)
   - A start from the New-session form, or a resume from the sessions pane, whose key is locked but
     whose target has an agent raises a passphrase prompt in the existing passphrase dialog. The
     subject is `<key> on <target>`.
   - The daemon runs `ssh-add <key>` on the target with `SSH_ASKPASS_REQUIRE=force`, `DISPLAY` set,
     and an askpass helper that reads one line from stdin. The passphrase travels only on that
     command's stdin, over the transport's pipes: never in argv, env or a file, and on Coder never
     through the one-shot's temporary stdin file. The decrypted key never leaves the target.
   - **A wrong passphrase is asked for again**, the subject saying the previous one did not unlock
     the key, up to three tries. Then the start fails naming the key and the target.
   - **A start from an agent tool** (`StartSession`, `spawn_conversation`, recognised by a non-empty
     `orchestrator_session_id`) has nobody at a form, so it fails fast with node 1's message.
   - **Every resume may ask**, bounded by the prompt's 120 s lifetime.
6. **The forwarding checkbox** (node 2)
   - It is shown beside the host field for a derived host, for every session type, never for an
     orchestrator or a project-home start.
   - It is unchecked every time, never remembered.
   - It is sent only together with the start's `target`.
   - A refused start shows the daemon's reason without the RPC code.

### What's Staying the Same

- A session on the daemon's own host, an `ssh_config_host` session (agent local, tools over ssh),
  and a split session are untouched.
- tddy starts no process on a target that outlives the session. It never starts an ssh-agent there.
- The transport's `BatchMode=yes` and its timeouts are unchanged.
- The Hosts screen's agent probe and Add-key flow are for tddy hosts and are unchanged.

## Impact Analysis

### Technical Impact

- `tddy-remote-shell`:
  - a forwarding setting on `SshShell` and `CoderShell`;
  - `InteractiveCommand` says whether it forwards;
  - a shell decorator that pins `SSH_AUTH_SOCK` for every command it runs.
- `tddy-service`: `StartSessionRequest.forward_ssh_agent = 52`.
- `tddy-changeset`: `SessionMetadata.forward_ssh_agent`.
- `tddy-tool-engine`: `StartSessionArgs.forward_ssh_agent`, in the schema with a target only.
- `tddy-agent-launch`:
  - the key check module;
  - `shell_for_session_target` takes the forwarding choice;
  - start and resume run the check;
  - the target tmux command refreshes the per-session link when forwarding.
- Node 2: `tddy-session-create-web` (and a story in `tddy-storybook`).
- Node 3: `tddy-agent-launch` and `tddy-host-service` (the prompt), plus the `tddy-web` slot.
- Start latency: one or two extra one-shot commands over the transport per start and resume.

### User Impact

- **Behaviour change.** A Coder session whose only key is on the operator's computer (in the
  operator's agent) now fails to start, with the error above, instead of starting with git that
  breaks later. The operator either loads a key on the target or ticks "Forward my SSH agent".
- An SSH target whose `~/.ssh/config` forwards the agent no longer forwards it to target sessions
  unless the session opts in.

## Implementation Plan

1. **Node 1** (`#target-key 1/3`): forwarding opt-in (transport, proto, record, tool), the key check
   at start and resume, the stable link, the refusal.
2. **Node 2** (`#target-key 2/3`): the "Forward my SSH agent" checkbox on the New-session form for a
   derived host, with its warning, and how the refusal reads in the form. Storybook first.
3. **Node 3** (`#target-key 3/3`): the passphrase prompt in the form slot, and loading the key into the
   target's agent with `ssh-add` and an askpass that reads stdin.

## Acceptance Criteria

- [ ] A target start whose key has no passphrase succeeds with forwarding off (node 1)
- [ ] A target start whose key has a passphrase and is already in the target's agent succeeds, and
      `~/.ssh/tddy-agent.sock` points at that agent (node 1)
- [ ] A target start whose key has a passphrase, on a target with no agent, fails `FAILED_PRECONDITION`
      naming the target, the key, the git host and the three fixes, and creates nothing (node 1)
- [ ] A target start whose key has a passphrase and is not loaded fails naming `ssh-add <key>` on
      the target (node 1; superseded for form starts by node 3)
- [ ] An `https://` remote needs no key check (node 1)
- [ ] The identity file checked is the one the target's ssh config names for the git host (node 1)
- [ ] Resume runs the check again (node 1)
- [ ] Coder runs without `--forward-agent`, and OpenSSH runs with `ForwardAgent=no`, unless the
      session opted in; the transport client then carries no daemon `SSH_AUTH_SOCK` (node 1)
- [ ] `forward_ssh_agent` without a `target` is `INVALID_ARGUMENT` (node 1)
- [ ] `forward_ssh_agent` is saved with the session and used again on resume (node 1)
- [ ] The `StartSession` tool accepts `forward_ssh_agent` with a target (node 1)
- [ ] With forwarding on, the tmux command refreshes the per-session link to the forwarded socket on
      each attach (node 1)
- [ ] The New-session form offers "Forward my SSH agent" for a derived host, off by default, and
      warns when it is on (node 2)
- [ ] A form start with a locked key on a target that has an agent asks for the passphrase and loads
      the key into that agent (node 3)
- [ ] A wrong passphrase is asked for again, up to three tries (node 3)
- [ ] A resume from the sessions pane asks the same way (node 3)
- [ ] An agent-tool start is never asked, and fails with node 1's refusal (node 3)
- [ ] A refused start reads as the daemon's reason, without the RPC code (node 2)

## References

- [`docs/dev/todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md`](../../../dev/todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md)
- PR #1068: `fix(remote-shell): forward the ssh agent into coder-target sessions`
- Changeset (node 1): `docs/dev/1-WIP/2026-12-03-target-key-check.md` on branch `fix/remote-session-ssh-key-resolution`
