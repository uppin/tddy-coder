# 2026-12-28 — The CI script checks run without nix

- `scripts/run-ci-script-checks.sh` runs the two halves of the `Generated code` job that need no build —
  the script tests of the `CI script tests` step and `scripts/generated-code.sh check` — on a host without
  nix, with the tool versions `bun.lock` names.
- The tools come from the private npm registry into a cache under `~/.cache/tddy/ci-script-tools/`, and the
  install is checked against `bun.lock` before the installed `bun` runs once: every package must resolve to
  the private registry with an integrity the lock names.
- `vite-prebundle.test.ts` needs the packages of a full `bun install`; without a repository `node_modules`
  it is reported as not run rather than failed.
