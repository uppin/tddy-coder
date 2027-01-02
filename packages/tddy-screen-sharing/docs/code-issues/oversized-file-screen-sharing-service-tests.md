# oversized-file: screen_sharing_service_tests

**Location:** `packages/tddy-screen-sharing/whole/wiring-tests/tests/host_desktop_streams_acceptance.rs`
(`src/screen_sharing_service_tests.rs` until `#flat-t4` 24b, which left one test there, 72 lines)
**Category:** oversized-file
**Detected:** 2026-12-20 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 1373 → 1397 production lines (+24 by #1271)
**Restructure:** required — a test-module split (one scenario group per file), `/code-restructuring`
territory only if the harness moves code; otherwise ordinary work
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-20 | 1373 → 1397 | first detection, at the gate; #1271 grew it by 24 lines |
| 2026-12-26 | 1399 | **worse** by 2 (1397 → 1399): `#flat-deps` 9/15 (#1379), the tests build the service with the `Fs` port |
| 2026-12-26 | 1400 | **worse** by 1 (1399 → 1400): `#flat-deps` 13/15 (#1383), the two stores share one disk port in a test. A test file: not decomposed here |
| 2026-12-28 | 1400 → 1401 | #1456 (`#flat-api` 1/9): touched by it and grown by 1 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of this streak. Still over budget, stays open |
| 2026-12-28 | 1401 → 1401 | #1472 (`#flat-ports` 2/16): touched and **unchanged** by it — `use` paths switch to the kernel's `:api` and the config library. Not split (same reason as before). Still over budget, stays open |
| 2026-12-28 | 1401 → 1401 | #1463 (`#flat-api` 8/9): touched by it and **unchanged by it** — the mechanical `tddy_ssh_key::` → `tddy_ssh_key_api::api::` path rename only. Still over budget, stays open |
| 2026-12-28 | 1401 → 1401 | #1539 (`#flat-t4` 1): touched and **unchanged** by it, a path rename only |
| 2027-01-02 | 1401 → 1374 | #1719 (`#flat-t4` 24b): the suite moved to the wiring part's `tests/` as one file, 17 tests; the gate no longer counts it as production source. **Not split** into one scenario group per file, which is what is left |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M c6948a6d..HEAD`, lines before the first `#[cfg(test)]`).
This file is a test module living in `src/` rather than `tests/`, so the gate counts it as
non-test source. The file was already far over budget before this PR.

## Why it matters here

A 1,397-line single-file test suite is the `duplicate-tests` / `misplaced-tests` question the
gate's exclusions exist for: acceptance suites in this repo are one scenario per file under
`tests/`, and this module predates that shape.

## What would close it

Moving the suites into `packages/tddy-screen-sharing/tests/` (one scenario group per file),
deferred to a follow-up branch after the `#vault-prompt` stack lands: n3
(`feature/vault-prompt/vault-unlock-gate`), n4 (`feature/vault-prompt/peer-prompt-relay`) and n5
(`feature/vault-prompt/mid-session-vault-unlock`) all touch this file, so a move here cascades
through their diffs. See `docs/dev/todo/2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md`.

## Verified by hand

2026-12-20: counted with `awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'`
on the file at HEAD (1397). The +24 lines are the `PromptReply` match-arm updates in the desktop
sign-in tests — this PR's consumer absorption, not new scenarios.
