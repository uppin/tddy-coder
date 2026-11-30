# Expired GitHub sign-in indicator

**Status:** planned (n18) · **Changeset:** [docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md](../../dev/1-WIP/2026-11-30-expired-github-login-indicator.md)

## Problem

GitHub can stop accepting the GitHub token a sign-in left in the operator's credential vault
(revoked, app de-authorised, token rotated elsewhere). Every daemon call made with it is answered
**HTTP 401 "Bad credentials"**. Until now nothing in the web or desktop UI said so: orchestrator
tools (`work_pr_read`, work-queue PR status) just failed, and the operator found out only by asking.

## Requirements

1. **"!" on the profile icon.** While the daemon has seen GitHub answer 401 to the signed-in
   person's token, the top-bar profile icon shows a red **"!"** badge. Its accessible name says to
   sign in again.
2. **Closeable tooltip.** Beside the icon a tooltip (`role="alert"`) says *"GitHub no longer accepts
   your sign-in. Sign in again."*, shows GitHub's answer (e.g. `HTTP 401: Bad credentials`), and
   offers **Sign in again** and a close (×) button.
3. **Closing hides the tooltip, not the problem.** Closing it keeps the "!" until the problem is
   cleared; the profile menu still explains the problem. The tooltip comes back only when the daemon
   reports a *different* problem text (a new rejection), or on a page reload.
4. **Sign in again** signs the operator out (the same action as *Sign out*), which leads to the
   sign-in screen; signing in afresh retains a new token.
5. **Clears on re-login.** A successful sign-in that retains a new GitHub token clears the state on
   the daemon; the "!" disappears at the dashboard's next status read (≤ 60 s, or at once on focus).
6. **The UI learns it by polling** `GetAuthStatus` every 60 s while signed in, and whenever the
   window regains focus. Asking never calls GitHub; the daemon reports only what its own calls saw.
7. **Agent tools say the same thing.** After a rejection, a tool that needs the account's token is
   refused with a message naming GitHub's 401 and *"sign in again in Tddy"* instead of retrying with
   the dead token. A session holding no sign-in to open the vault with (e.g. resumed after a daemon
   restart) is told to *sign in again and restart the session*, not
   *"no credential vault is available to this session start"*.

## Out of scope

- Detecting a dead token proactively (no background `GET /user` probe).
- Persisting the rejected state across a daemon restart (memory only; the next failing call
  records it again).
