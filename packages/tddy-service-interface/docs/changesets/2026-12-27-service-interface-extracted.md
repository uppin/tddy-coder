# 2026-12-27 — The protocol of tddy-service became the crate tddy-service-interface

**Type:** Refactor

`#flat-api` 1/9. The generated protocol of `tddy-service` — the protobuf / connect-rpc / tonic
code, the combined descriptor, `tonic_status`, the wire constants, the redacted `Debug` impls and
the pure frame builders — is now `packages/tddy-service-interface`, a crate of class `interface`
built by the same build script and protoc step (moved from `tddy-service` with `build/` and
`buf.*`). `tddy-codegen`'s `TONIC_STATUS_PATH` names the interface crate, so the adapters it emits
reach `to_tonic_status` / `to_rpc_status` as `tddy_service_interface::…`.

- 33 deep modules that needed only the protocol now depend on `tddy-service-interface`; their
  `tddy_service::` paths were rewritten to `tddy_service_interface::` by a scripted rename.
- `tddy-service` depends on the interface and re-exports it, so every `tddy_service::proto::…`
  path keeps resolving; the implementations, the transcript I/O and the conversions that reach
  `tddy-codegen`-free `tddy-core` types stayed.
- `tddy-livekit` and `tddy-worktree-service` and the other 31 callers are cut off the
  implementation; `examples/echo_server` — the web-test echo fixture, which serves
  `EchoServiceImpl`, an implementation — moved from `tddy-livekit` to
  `tddy-livekit-compat-tests` (the wiring node may carry an implementation dependency), with
  `bazel/binaries.tsv`, `bazel/acceptance/cargo-examples.txt` and `scripts/bazel-bins.test.ts`
  following.
- `tools/flat-dependencies`: 33 allowlist rows deleted (`P2`, `P25`, `P43`, `P52`, `P63`, `P109`,
  `P162`, `P167`, `P173`, `P179`, `P185`, `P192`, `P200`, `P212`, `P221`, `P223`, `P226`, `P232`,
  `P238`, `P241`, `P275`, `P330`, `P336`, `P339`, `P351`, `P356`, `P362`, `P369`, `P378`, `P389`,
  `P395`, `P408`, `P204`) with their `MAY_STAY` lines; `crates.json` gains the `interface` row.
  Allowlist 544 → 511 rows, no row added. `guard_test` is the acceptance test: red on the
  contract commit, green once every edge was cut.
- No behaviour change: the four protocol tests moved from `tddy-service` to
  `tddy-service-interface` unchanged but for their home.
