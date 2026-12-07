# 2026-12-06 — n2 `logs` does not bound a page's answer size at the daemon

**Category:** Hardening (trust boundary)
**Source:** `#app-debug` n2 (`logs`, PR #1161), `/validate-prod-ready`

A page's `AnswerRequest` body (`LogLines`, `LogLevel`, `error`) is forwarded verbatim through
`RequestPump` into the tool result. The daemon validates **who** answers (the token must resolve to
a non-agent caller, the answer must come from the window the request went to, and it is accepted
once) but nothing about the answer's **size or shape**: a misbehaving page could return an
arbitrarily large `LogLines`, which the audit records only as a result byte count and hash.

Mitigating: the page authenticates with the operator's own token over an attested transport (HTTP or
the desktop IPC bridge), so it is operator-owned software, and the 2,000-line bound holds whenever
the page's own capture (`logCapture.ts`) is the source.

**Why deferred:** not this node's planned scope — the threat model n2 inherits (T9 logs part, T10,
T11) covers the log content path, and `/validate-prod-ready` raised it as a warning, not a blocker.

**What closing it takes:** a sanity bound at the daemon on a log answer (cap the `LogLines` line
count or total bytes, refuse beyond it with a `Refusal` the pump audits), plus a test in
`packages/tddy-daemon-rpc/tests/app_debug_logs_acceptance.rs` driving an oversized answer through
the real service.
