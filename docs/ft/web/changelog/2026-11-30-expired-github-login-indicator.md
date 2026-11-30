# 2026-11-30 — The profile icon says when GitHub stops accepting the sign-in

While the daemon has seen GitHub answer HTTP 401 to the signed-in person's GitHub token, the
top-bar profile icon carries a red **"!"** badge whose accessible name says to sign in again. A
tooltip (`role="alert"`) says *Sign in again*, shows GitHub's answer (e.g.
`HTTP 401: Bad credentials`), and offers **Sign in again** and a close (×) button. Closing hides
the tooltip but keeps the "!"; the profile menu still explains the problem above *Sign out*.
The tooltip returns only for a different problem, or on a page reload. **Sign in again** signs
out — the same action as *Sign out* — leading to the sign-in screen; signing in afresh retains a
new token and clears the state. The dashboard learns the state by polling `GetAuthStatus` every
60 s while signed in and whenever the window regains focus; asking never calls GitHub.

Agent tools say the same thing: after a rejection, a tool needing the account's token is refused
with a message naming GitHub's 401 and *"sign in again in Tddy"* instead of retrying with the
dead token.

See [App shell § User avatar](../app-shell.md#user-avatar--expired-sign-in-indicator) and the
[requirements](../expired-github-login-indicator.md).
