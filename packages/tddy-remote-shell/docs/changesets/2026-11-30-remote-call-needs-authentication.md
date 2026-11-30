# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

`classify_auth_prompt` recognises the four credential prompts a clone or fetch prints from a
terminal nobody types into — Coder's external auth (with its url), git refusing to prompt, GitHub's
SAML SSO (with the page it names), ssh refusing every key. An `ExecRequest` marked
`fail_on_auth_prompt()` has every transport wrap its runner in an `AuthWatch` that stops the
command on the target at the first prompt and fails the call
`RemoteShellError::NeedsAuthentication { address, kind, url }` at once, instead of waiting until
its deadline; `RemoteCallOutcome` gained `NeedsAuthentication`. A slow command printing progress is
never cut off.
