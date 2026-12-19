# 2026-12-19 — A target with no agent gets one; no refusal suggests ssh-add (n125, PR #1255)

- `PromptWait::Within(Duration)`: a wait bounded by the caller (a session start's deadline).
- `settle_git_key` / `settle_key_for_ssh_host` with `AskOperator` on a `KeySite::Target` whose
  key is locked and has no agent start one (`target_git_key::start_the_target_agent`:
  `ssh-agent -s -a ~/.ssh/agent.sock`, pid in `~/.ssh/tddy-agent.pid`, a stale socket removed first)
  and check again; `FailFast` starts nothing; an agent that cannot start is `Unreachable`.
- Every `KeyRefusal` text names the key and offers start again and answer tddy's passphrase
  prompt, give the key no passphrase, or Forward my SSH agent — never `ssh-add`.

Cross-package: [docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md](../../../../docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md)
