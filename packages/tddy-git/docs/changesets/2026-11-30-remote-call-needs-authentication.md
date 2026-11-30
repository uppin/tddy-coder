# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

Remote clones and fetches mark their `ExecRequest` `fail_on_auth_prompt()`: a credential prompt the
askpass still prints (Coder's `gitaskpass` runs for an account that is not linked;
`GIT_TERMINAL_PROMPT=0` does not stop an askpass program) stops the transfer at once with
`RemoteShellError::NeedsAuthentication`, naming the url to authenticate at. `GIT_ASKPASS` is never
cleared — that would break Coder external auth for a linked account and lose the url.
