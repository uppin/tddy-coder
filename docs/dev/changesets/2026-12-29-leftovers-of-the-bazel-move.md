# 2026-12-29 — Leftovers of the Bazel move: unused directives, resolved entries and outdated text

**Type:** Cleanup

- `scripts/bazel-acceptance.sh` no longer reads `macos-build` and `macos-test`: no acceptance list used them. They
  are unknown directives now.
- `docs/ft` names the Bazel command or script where it told people to build or test this repository with cargo.
- The entries on the type errors of the web tests carry the counts measured on 2026-12-29 (778 in five packages) and
  how to measure them.
- The changesets of `tddy-session-create-web` and `tddy-terminal-web` link the entries that stay.
- The entry on the `qemu-img` tests says what is missing: no CI job runs or counts them.

## Backlog

Resolved:

- *The acceptance runner's `macos-build` / `macos-test` directives have no user*
  (`2026-12-26-macos-acceptance-directives-have-no-user`): removed.
- *`publish.sh` does not ship `tddy-ios-emulator`* (`2026-11-27-publish-sh-does-not-ship-tddy-ios-emulator`): the
  `.deb` installs every name of `./install`'s `INSTALLED_BINARIES`, which holds it.

Deleted as duplicates:

- *`tddy-session-create-web` does not typecheck (235 errors)*
  (`2026-11-07-create-session-package-typecheck-errors`), replaced by
  `2026-11-07-session-create-web-specs-do-not-typecheck`.
- *`tddy-terminal-web` does not typecheck (17 errors)* (`2026-11-07-terminal-package-typecheck-errors`), replaced by
  `2026-11-07-terminal-web-does-not-typecheck`.
