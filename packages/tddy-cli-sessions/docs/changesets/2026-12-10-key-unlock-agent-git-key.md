# 2026-12-10 — A managed workflow's toolcall listener carries the `ssh-key` handler

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

`start_session_toolcall_listener`, `set_up_managed_workflow` and `resume_managed_workflow` take the
session's `ssh_key_handler` beside its `github_credential_handler` and bind it onto every accepted
connection, so an agent's `git-ssh` wrapper reaches the session's host through the managed
workflow's own listener.
