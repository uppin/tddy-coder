# 2026-12-29 — The generated-code check and the CI script tests run without nix

**Type:** CI

- The job `Check generated code and test the CI scripts` installs `bun` 1.3.11 and `node` 20.20.2 with GitHub's setup
  actions, the versions of the nix shell. It used nix for nothing else.
- The job is required for every pull request. It failed when `releases.nixos.org`, where the nix installer comes from,
  did not answer.
- `scripts/run-ci-script-checks.test.ts` fails when the job's `bun` is not the version Bazel's web tests pin.
