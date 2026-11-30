# 2026-11-30 — `useAuth` polls `GetAuthStatus` for the credential problem

**Type:** Fix

`useAuth` fills `githubCredentialProblem` from `GetAuthStatus` at session establishment —
`REJECTED` carries GitHub's answer, anything else clears it — and re-reads it every 60 s while
signed in and whenever the window regains focus, clearing the timer and listener on unmount.
A fresh sign-in (`adoptSession`) clears it. Only an authenticated answer moves the problem; a
transient failure waits for the next tick. Covered by
`AuthGithubCredentialPollingAcceptance.cy.tsx` (establish, 60 s poll, focus).

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
