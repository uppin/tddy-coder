# Initial Discovery: Snapshot packaging and publisher (#snapshot 3/4)

**Changeset**: [2026-12-04-snapshot-publish.md](./2026-12-04-snapshot-publish.md)
**Date**: 2026-12-04
**Passes**: 1

## Combined Conclusions

- **What node 2 hands over**: artifacts `tddy-release-x86_64-unknown-linux-gnu` and
  `tddy-release-aarch64-unknown-linux-gnu` (flat, `INSTALLED_BINARIES` + `tddy-supervisor`, 0755,
  1 day) from master's release runs of `ci.yml`. Release runs are identified by
  `needs.gate.outputs.profile == 'release'`.
- **The binaries are nix-linked.** Interpreter and RPATH point into `/nix/store` (`ci.yml` "Pack the
  loader closure…" explains the `203/EXEC` failure that causes). nixpkgs is `nixos-unstable`
  (`flake.nix:5`); `patchelf` is not in the dev shell's `packages` (`flake.nix:89`). Docker is
  available on GitHub's Ubuntu runners (both architectures), so smoke runs in `ubuntu:22.04` /
  `ubuntu:24.04` containers are cheap.
- **`.deb` packaging is fused with upload** in `publish.sh` (build tree, `dpkg-deb`, optional
  `dpkg-sig`, then `rsync` to an apt repo). The package needs: the release binaries, `codex-acp`
  from `node_modules/@zed-industries/codex-acp-<os>-<cpu>/bin/codex-acp` (version 0.11.1 in
  `package.json:26`, platform-specific optional package → needs `bun install` on each architecture's
  runner), `packages/tddy-web/dist`, `daemon.yaml.production`, a generated systemd unit. Version
  defaults to `packages/tddy-coder/Cargo.toml` `version = "0.1.0"`.
- **The web bundle** is built by `web.yml` `Web build` (`bun scripts/web-ci.ts build`) and never
  uploaded.
- **The gate spans two workflows** (`ci.yml`: Rust lint/build/tests; `web.yml`: Web build/lint/
  tests 1–3). Both run on the same master push; whichever finishes last can publish. The ruleset's
  required contexts are spelled out as JSON in `docs/dev/guides/ci.md` § Making the checks required
  — a test can parse that block so the publisher's list cannot drift from the documented ruleset.
- **`workflow_run`** is taken from the default branch — harmless for a master-only publisher, but
  `snapshot.yml` cannot be exercised from a PR. Every decision it makes must therefore live in a
  tested script, and the workflow gets a `workflow_dispatch` dry-run.
- **`GITHUB_TOKEN`** with `contents: write` can create/edit releases and move tags; downloading
  another run's artifacts needs `actions: read` and the run id; reading check runs needs
  `checks: read`. A release made with `GITHUB_TOKEN` triggers no workflows.
- **No release exists** (`gh release list` empty), so the first publish creates `snapshot`.
- **Shipped-set TODO**: the packaging reads node 2's staged set; it never lists binaries.

## Exploration 1

### Sequence

1. Read `publish.sh` in full (pass 1 of node 1's discovery) — deb layout and the upload half.
2. `grep -n 'patchelf|dpkg|packages = |buildInputs' flake.nix` — no patchelf; packages at line 89.
3. `grep -n '^version' packages/tddy-coder/Cargo.toml` → `0.1.0`; `grep codex-acp package.json` → 0.11.1.
4. Re-read `ci.md` § Making the checks required (ruleset JSON) and § VM tests (`workflow_run`
   constraint).
5. Node 2's changeset § Draft PR contract — artifact names and contents.

### Findings

See Combined Conclusions.
