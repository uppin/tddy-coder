# 2026-12-20 — Mount `OperatorPromptService` on HTTP and Desktop IPC

**Type:** Feature

The service is mounted on the HTTP router and the Desktop IPC roster, so the browser reaches it
over same-origin `/rpc` and Tddy Desktop over IPC. One line per transport, as the mount grows.

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
