# 2026-12-25 — Libraries take their stdio framing from whoever wires them

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/stdio-contract` (standalone)
**PR:** `#1374` (`#flat-deps` 4/15)
**Snapshot mode:** full

## Summary

Cuts nine deep → deep edges of the flat-dependency allowlist to `tddy-stdio` without changing behaviour.
`tddy-agent-launch`, `tddy-cli-sessions`, `tddy-coder`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`,
`tddy-session-tool-client`, `tddy-toolcall`, `tddy-tools` and the tests of `tddy-workflow-recipes` no longer
name the framed endpoint. The port and the two ways of handing it over are described in
[`tddy-stdio`'s endpoint doc](../../../packages/tddy-stdio/docs/stdio-endpoint.md#the-stdioframing-port).

## Technical changes

- **Contract part `tddy-stdio-contract`** (class `contract`): `StdioFraming`, `StdioClient`, `BidiSender`.
  `tddy-stdio` implements it (`tddy_stdio::framing()`).
- **Library for tests `tddy-stdio-testing`**: the port over the codec and engines of `tddy-rpc`.
  `packages/tddy-stdio/tests/test_framing_interop.rs` holds the two to the same wire.
- **Constructors**: `AgentToolSockets::new(placement, framing)`, `HostSessionSockets::new(framing)`,
  `StdioSandboxClient::new` over `Arc<dyn StdioClient>`.
- **Installed once per process**: the toolcall relay, the session tool client and the sandbox bridge read a
  framing the binary installs at startup.
- **Tests-only part `tddy-tools/whole`**: the `execute-tool-stdio-fixture` binary and the suite that drives it.
- **`exposed_terminals`** (`tddy-cli-sessions`): each test writes its stub agent once, through
  `write_executable_script`. Rewriting one shared script for a second session truncated it under the first
  session's shell (the barrier timeout) or failed the write with `ETXTBSY`: 5 of 20 runs failed on `master`, 2 of 20
  on this branch before the change, 0 of 40 after it.
- **Rows deleted:** `P423`, `P435`, `P444`, `P456`, `P467`, `P543`, `P563`, `P566`, `T69`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 548 | 540 |
| `T` rows | 55 | 54 |

## Left open

- `P553` (`tddy-supervisor`), `P478` (`tddy-index-daemon`) and `P508` (`tddy-sandbox-runner`) stay: each is a
  program of its own, so nothing above it can hand it a framing. They need their binaries moved into wiring
  parts.
- `P531` (`tddy-session-lifecycle`) stays with the work that carves that crate; its default builders install
  the framing meanwhile.
- File length, production lines to the first `#[cfg(test)]`: `tddy-toolcall/src/toolcall/listener.rs`
  868 → 871, `tddy-coder/src/run.rs` 2372 → 2372 (+6 below that line), `tddy-sandbox-runner/src/host_relay.rs`
  1062 → 1062. Recorded in their code-issue records.
- `session_action_pipeline_integration` failed at random on `master` (a `Broken pipe` from the input mapper): fixed by `#1397`.
