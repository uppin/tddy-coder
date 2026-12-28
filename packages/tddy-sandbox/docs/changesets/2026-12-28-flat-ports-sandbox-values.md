# 2026-12-28 — The sandbox's plan values get an api and its pure rules a library

**Type:** Refactor

- `tddy-sandbox` gains two parts beside the deep module. `api/` (`tddy_sandbox_api`, built from
  `api/`) is the interface: the plan and spec values a caller assembles a jail from
  (`SandboxBuilder`, `SandboxPlan`, `SandboxSpec` and the mount/read/copy/symlink/secret/policy/
  network/limits sub-specs), the egress policy (`network.rs`), `SandboxError` and the log-name
  constants. `rules/` (`tddy-sandbox-rules`, a `library`) is the pure rules: the context glob and
  path matching, the context manifest and its diff, the link rules, the managed-codebase preamble,
  the read baseline (`system_baseline_reads`, `ReadSpec`), `sha256_hex`, `egress_log_path`,
  `session_id_from(lookup)` and the pure `SandboxSpec::short_ipc_socket_path(lookup)` (the FNV-64
  name derivation, no filesystem). The deep module depends on both and re-exports them at its root,
  so every `tddy_sandbox::…` path a caller had keeps working; the interface re-exports the library,
  so a caller that may not depend on the implementation reaches everything from one crate.
- Two purity moves made the rules possible. `session_id_from(lookup)` replaced
  `session_id_from_env` on the pure side — the env lookup stays as the implementation's
  `session_id_from_env`, and `tddy-session-tool-client` re-exports the pure function
  (`tddy-discovery`'s roster seed passes the env lookup at its call site).
  `SandboxSpec::short_ipc_socket_path` split the same way: the pure function on the `:api`, the
  lookup `short_ipc_socket_path_on(fs, session_id)` in the implementation (canonicalize, falling
  back to the raw temp dir as before). The context value types (`ContextEntry`, `ContextManifest`,
  `ContextLink`, `ContextReach`, and `ReadSpec`/`ReadKind`/`ReadReason` with them) live in the
  rules library and the `:api` re-exports them — `diff_manifests`, `allow_listed_link` and the
  matching rule need them, and a library may not depend on an interface.
- Six allowlist rows are cut and their `MAY_STAY` lines with them — `T62` (`tddy-daemon-rpc`),
  `P455` (`tddy-daemon-kernel`), `P501` (`tddy-sandbox-qemu`), `P535` (`tddy-session-split`),
  `P530` (`tddy-session-lifecycle`), `P542` (`tddy-session-tool-client`) — and the
  flat-dependency guard is green with the rows deleted. `crates.json` gains the `tddy-sandbox-rules`
  library row; `tddy-sandbox/api` joined `FLAT_DEPENDENCY_PACKAGES`.
- The five callers that need only the values and rules depend on the `:api` alone
  (`//packages/tddy-sandbox/api:api`); their Cargo manifests keep the `tddy-sandbox` stand-in (the
  interface has no Cargo package; Bazel is the only build). The non-row callers
  (`tddy-agent-launch`, `tddy-daemon-sandbox`, `tddy-sandbox-app`, `tddy-tools-cli`'s tests) got the
  mechanical rename to `short_ipc_socket_path_on`.
- `tddy-daemon-rpc`'s `in_jail_conversation_acceptance` moved to
  `tddy-daemon-rpc/whole/wiring-tests` with the implementation dep, the seatbelt capability and the
  staged runner — the one suite that reads the egress logs; the diagnostics
  (`format_egress_logs_on`/`append_line_on`) stayed in the implementation, and `egress_log_path`
  alone went to the rules.
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths, the targets it depends on, the lookup helper it passes, or the package it lives in. New
  unit suites (`egress_policy_unit`, `sandbox_builder_unit`) pin the moved `:api` surface through
  the crate's re-exports, where it has always lived.

Node p3 of 16 in `#flat-ports`, stack `sandbox` position 1 of 2 (#1473; p11, sandbox-ports, takes
the remaining rows).

Split out of the changeset of the same date in `docs/dev/changesets/`.
