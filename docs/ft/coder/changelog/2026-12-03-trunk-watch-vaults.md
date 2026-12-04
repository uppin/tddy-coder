# 2026-12-03 — The GitHub inbox reads with the project's vault account

Fixed the work queue's live PR status, its checks and the trunk-commit activity on a daemon whose
projects use vault accounts: every read through the GitHub inbox refused with "no credential vault
is available to this session start", so `pr_status` was null for every work item, the queue showed
no checks, and no trunk commits were announced. The inbox's project source now resolves the
project's vault token from the credential vaults the host holds at read time — a daemon that
attaches its vaults after it installs the inbox is served from the first read, and a daemon with no
vaults still refuses with the same message. Local `gh` projects and the per-project credential
rules are unchanged. (#pr-groups 3/5)
