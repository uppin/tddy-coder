# 2026-11-30 — A GitHub token GitHub rejects is recorded, reported and refused

A retained GitHub token GitHub stops accepting (revoked, app de-authorised, rotated elsewhere)
used to surface only as a `WorkflowError` string naming HTTP 401. The daemon now classifies the
401, records it against the vault owner in memory until a fresh sign-in clears it, reports it
from `GetAuthStatus` (`GitHubCredentialState` `REJECTED` plus GitHub's answer), and refuses to
hand out the dead token again — the refusal names the 401 and asks to sign in again in Tddy. A
session whose vaults are wired but which holds no sign-in (resumed after a daemon restart) is
told to sign in again and restart the session, not that no vault is available. Local gh
projects are unaffected: the host's `gh` token says nothing about the sign-in. Nothing is
persisted: a restart forgets the state and the next failing call records it again.

See [Session auth § A token GitHub stops accepting](../session-auth.md#a-token-github-stops-accepting-added-2026-11-30) and the [web requirements](../../web/expired-github-login-indicator.md).
