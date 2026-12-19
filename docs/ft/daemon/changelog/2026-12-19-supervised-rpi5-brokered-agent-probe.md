# 2026-12-19 — Supervised hosts probe the OS user's ssh-agent as that user

- `GetHostTooling`'s `ssh-agent` cell and every `WellKnownAgentSockets` caller
  (clone planning, key gating, SSH fetches) now resolve the live agent on
  supervised hosts: discovery and `ssh-add -l` key listing run as the OS user
  through the supervisor, across all five `/run/user/<uid>` candidates with the
  key-holding agent winning.
- A probe that cannot run (supervisor refused or unreachable) reports the refusal
  instead of "no agent", and an empty agent still reads as reachable with no keys.
