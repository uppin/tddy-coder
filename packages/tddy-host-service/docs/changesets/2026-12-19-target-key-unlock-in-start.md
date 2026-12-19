# 2026-12-19 — An abandoned passphrase prompt is withdrawn (n125, PR #1255)

- `HostPromptRegistry::withdraw(prompt_id)` (default no-op): `InMemoryHostPromptRegistry` removes
  an unanswered prompt and reports it `PromptResolution::Cancelled`; an answered or unknown one is
  left alone.
- The askpass endpoint's loader ask withdraws its prompt when dropped mid-wait (a drop guard
  disarmed once the wait returns).

Cross-package: [docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md](../../../../docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md)
