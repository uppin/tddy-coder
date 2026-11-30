# 2026-11-30 — The profile icon shows "!" with a closeable sign-in-again tooltip

**Type:** Fix

`UserAvatar` reads `githubCredentialProblem` from the auth port: a red "!" badge
(`user-profile-attention`) while a problem is recorded, a `role="alert"` tooltip
(`github-signin-again-tooltip`) with *Sign in again* (`github-signin-again-action`, signs out)
and × (`github-signin-again-dismiss`), and the problem above *Sign out* in the profile menu
(`profile-menu-github-problem`). Dismissal is component state keyed by the problem text. Covered by
`UserAvatarSignInAgainAcceptance.cy.tsx` and the `SignedIn` / `SignInAgain` stories.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
