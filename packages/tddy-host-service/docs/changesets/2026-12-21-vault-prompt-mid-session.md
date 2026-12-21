# 2026-12-21 — An unanswered ask withdraws its prompt as it expires

**Type:** Fix

`askpass` ended a wait that nobody answered leaving its prompt pending until its real-clock
expiry or the next prompt's reap. The wait now withdraws the prompt as it expires ([W] fix),
so an expired mid-session vault call leaves nothing pending. Answered and declined prompts
were already resolved on delivery and are untouched.

Cross-package scope: [`2026-12-21-vault-prompt-mid-session.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-mid-session.md).
