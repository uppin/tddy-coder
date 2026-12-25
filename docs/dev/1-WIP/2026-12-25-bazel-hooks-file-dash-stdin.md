# 2026-12-25 — fix(remote-shell): a one-shot's command now gets the wrapper's stdin on dash workspaces

**Type:** Bug fix (runtime, shell portability)
**Branch:** `fix/bazel-hooks-file-group` (base `master`)

Three Linux-only Bazel failures from #1362's CI — `tddy-agent-launch`'
`test-coder_agent_launch_acceptance` ("the hooks file is JSON: EOF while parsing a
value"), `tddy-session-driver`'s `test-session_driver_hooks_acceptance` ("the launch
installed no PostToolUse hook", an empty hook log) and
`test-session_driver_one_call_acceptance` ("ssh-add exited without a word", "the
script was handed a manifest") — are one bug.

## Cause

A remote-shell one-shot feeds a command's stdin by decoding it into a temp file,
pointing the wrapper shell's stdin at that file (`exec < file`), and then running the
command in the background as its own process group (`bounded()` in
`packages/tddy-remote-shell/src/coder/one_shot.rs`: `sh -c … &`). POSIX shells hand a
background job `/dev/null` for its stdin when job control is off, and dash — `/bin/sh`
on Debian/Ubuntu workspaces — does so even with `set -m`; bash-as-`sh` (macOS)
inherits the shell's stdin instead. So on a Linux workspace every `write_file`
one-shot (`cat > path`, fed from the decoded file) ran with `/dev/null` as its stdin
and wrote an empty file, successfully: empty hooks files, empty manifests, empty
hook logs. Verified directly: `printf 'PAYLOAD' | dash -c 'cat & wait'` prints
nothing, while the same line under bash prints the payload, and handing the bytes
over on a spare fd (`exec 4<&0`, then `<&4` on the background command) works under
both.

## Decisions

The fix is in the production wrapper, not the tests: a real Coder/ssh workspace
whose `sh` is dash loses every file written through a one-shot in exactly this way,
so this is not a test-only fallback and nothing depends on the test environment.
The command's stdin now travels the same path on every `sh`, which is what the
wrapper already promised ("With no stdin the shell's stdin is `/dev/null`" — unchanged:
fd 4 then simply names `/dev/null`).

## Change

- `packages/tddy-remote-shell/src/coder/one_shot.rs`: `bounded()` copies the
  wrapper's stdin to fd 4 (`exec 4<&0`) and hands it to the background command
  explicitly (`sh -c … <&4 … 4>&-`); the watchdog closes fd 4 too, so a surviving
  watchdog holds neither the command's stdin nor its output. The doc comment on
  `bounded()` records the dash behaviour.
- New unit test `the_command_reads_the_wrappers_stdin_from_its_background_job`:
  runs `bounded("cat")` under the host's `/bin/sh` with a payload file as stdin and
  expects the payload back. It fails on the old wrapper under dash and passes after.

## Checked (Linux arm64, Bazel only)

- All three named targets failed before and pass after; the new unit test is red
  before and green after (`tddy-remote-shell-unit`, 44 tests).
- `scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt
  bazel/acceptance/sibling-sources.txt bazel/acceptance/runtime-libs.txt` all pass
  (55 tests).
- `bazel/acceptance/agent-launch.txt` is green except
  `test-real_git_interop`, which is group B of the same #1362 fallout and is parked
  on #1341 (`tddy-tools-cli` onto Bazel plus multi-package `test_bins` staging); it
  fails there with "tddy-askpass is not built", untouched by this change.
- Cargo not run locally; CI verifies the cargo side.
