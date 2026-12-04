# 2026-12-04 — NewSessionModal, one launcher for four session kinds

A project header's **"+"** now opens **NewSessionModal**, a dialog over the drawer that starts any
of four kinds of session from one prompt box, replacing the orchestrator composer:

- **Coding** — a coding-agent CLI session with any served agent, roster-filtered model, effort,
  provider and branch name, on a daemon or a target.
- **Orchestrator** — as the composer did, with only `project_home_main` agents offered (the others
  listed disabled with the reason) and the project's saved orchestrator defaults pre-filled.
- **Main checkout** — a writable agent session on the project's primary checkout; a second live
  agent on the same checkout is refused by the daemon, naming the holder.
- **Shell** — a `workspace` session in the home directory, a new worktree or an existing worktree,
  on a daemon or a target, with a Bash or tmux tab opened on it.

The kind picker remembers the kind last started from it in the browser (Orchestrator on first use),
and a kind a host cannot serve is disabled with the reason. The modal applies the harness ↔ model
pairing to the models it offers: Claude models only in Claude Code, `gpt-*` only in Codex, `glm-*`
and `glm-5p3-flash` only in Cursor, Composer only behind an explicit **Use Composer** choice.
**More options** opens the New-session form pre-filled with the Coding values.

Daemon side, a `workspace` session now runs on a target (its worktree cut and removed there), in an
adopted `repo_path`, or in the home directory (`StartSessionRequest.home_directory`) — none of the
three ever removes a directory the daemon did not create — and the daemon refuses a second live
agent session on a project's primary checkout through `repo_path` and through
`work_on_selected_branch` reuse.

See [Session drawer § New session modal](../session-drawer.md#new-session-modal),
[Create-session package § New session modal](../create-session-package.md#new-session-modal) and
[Project concept § The primary-checkout claim](../../daemon/project-concept.md#the-primary-checkout-claim).
