# 2026-12-28 — The sandbox's plan values get an api and its pure rules a library

**Type:** Refactor

- `tddy-sandbox` gains an `:api` and a rules library, and the six callers that need only those stop
  depending on the implementation. The `:api` (`tddy-sandbox/api`, `tddy_sandbox_api`) holds the
  plan and spec values a caller assembles a jail from, the egress policy, `SandboxError` and the
  log-name constants; the `library` part `tddy-sandbox-rules` holds the pure rules — the context
  glob and path matching, the context manifest and its diff, the link rules, the managed-codebase
  preamble, the read baseline, `sha256_hex`, `egress_log_path`, `session_id_from(lookup)` and the
  pure `SandboxSpec::short_ipc_socket_path(lookup)`. The deep module re-exports both at its root,
  the interface re-exports the library, and every `tddy_sandbox::…` path a caller had keeps
  working. Materialising, logging and context-directory I/O stay in the implementation; p11 of the
  streak (`#flat-ports` sandbox-ports, #1483) puts them behind ports.
- Six allowlist rows are cut and their `MAY_STAY` lines with them — `T62` (`tddy-daemon-rpc`),
  `P455` (`tddy-daemon-kernel`), `P501` (`tddy-sandbox-qemu`), `P535` (`tddy-session-split`),
  `P530` (`tddy-session-lifecycle`), `P542` (`tddy-session-tool-client`) — and the
  flat-dependency guard is green with the rows deleted. `crates.json` gains the
  `tddy-sandbox-rules` library row; `tddy-sandbox/api` joined `FLAT_DEPENDENCY_PACKAGES`.
- The five value-and-rules callers depend on the `:api` alone
  (`//packages/tddy-sandbox/api:api`); their Cargo manifests keep the `tddy-sandbox` stand-in (the
  interface has no Cargo package; Bazel is the only build). The non-row callers
  (`tddy-agent-launch`, `tddy-daemon-sandbox`, `tddy-sandbox-app`, `tddy-tools-cli`'s tests) got
  the mechanical rename to `short_ipc_socket_path_on`; `tddy-discovery`'s roster seed passes the
  env lookup to the re-exported pure `session_id_from`.
- `tddy-daemon-rpc`'s `in_jail_conversation_acceptance` moved to
  `tddy-daemon-rpc/whole/wiring-tests` with the implementation dep, the seatbelt capability and the
  staged runner — the one suite that reads the egress logs. The egress-log *reading* stayed in the
  implementation (a library reads no files, the `tddy-users-file` precedent); `egress_log_path`,
  the path rule, went to the rules.
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths, the targets it depends on, the lookup helper it passes, or the package it lives in. New
  unit suites (`egress_policy_unit`, `sandbox_builder_unit`) pin the moved `:api` surface.
- File-length gate (measured): no file this PR touched crossed the 500-production-line budget.
  Already at or over it and not grown: `tddy-sandbox-app`'s `spawn.rs` (693, record row added),
  `tddy-sandbox`'s `builder.rs` — which the PR moved to `api/builder.rs` and shrank to 598, its
  record updated with the move — and `tools/flat-dependencies/guard_test.py` (1067, a test suite;
  the budget is a non-test metric, no record).

Node p3 of 16 in `#flat-ports`, stack `sandbox` position 1 of 2 (#1473; p11, sandbox-ports, #1483,
takes the remaining rows). The sandbox package's own entry is
[here](../../packages/tddy-sandbox/docs/changesets/2026-12-28-flat-ports-sandbox-values.md).
