# 2026-12-10 — A target agent's git asks mid-session, and an agent-tool start asks through the inbox

- A target session's agent whose git key leaves the target's agent mid-session — the key's lifetime
  ends, the target restarts the agent, someone runs `ssh-add -D` — no longer fails its next git
  command. The target agent's git reaches ssh through `tddy-tools git-ssh`, which asks the session's
  daemon (`SettleOwnSshKey`, hook-token authenticated); the daemon settles the key **on the target**,
  asking the session's owner (`AgentGit`, 10 minutes) and loading the key with the configured
  lifetime, before the agent's ssh runs in batch mode.
- A start or resume made through an agent tool asks the orchestrating session's owner through the
  inbox with the mid-session wait instead of failing fast on a locked key — for the clone and for
  the daemon host's dial of the target alike. A daemon with no askpass endpoint, or a caller with no
  GitHub user, still fails fast, naming the key and `ssh-add <key>` as the fix.
- A forwarded-agent session skips the target key check entirely, as before.

See [A target session's git key](target-session-ssh-key.md).
