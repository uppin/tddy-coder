# 2026-12-31 — Ports for the conditional transports

**Type:** Refactor

- `api` gains `ConditionalTransports` (implemented by `GithubConditionalTransports`) and
  `REJECTED_CREDENTIAL_ANSWER`; `is_rejected_credential` left for its caller.

Node n41 of `#flat-t4` (#1629).
