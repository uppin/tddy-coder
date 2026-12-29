# 2026-12-29 — `./install` installs the GitHub release binaries by default

**Type:** Feature

- `./install` (`--systemd` and `--desktop`) downloads its binaries from this repository's
  GitHub release: the rolling `snapshot` pre-release from green master
  (`tddy-snapshot-<triple>.tar.gz` + `tddy-web-snapshot.tar.gz`, plus the Linux desktop
  `.deb` for `--desktop`), verified against the release's `SHA256SUMS` and staged in a temp
  directory removed on exit. The repo is `INSTALL_GITHUB_REPO`, else the checkout's GitHub
  origin, else `uppin/tddy-coder`; the tag is `INSTALL_RELEASE_TAG` (default `snapshot`).
  Download is `gh release download` when `gh` is present, else `curl`.
- `--from-build` installs this checkout's build: binaries from `target/release`, the web
  bundle from `packages/tddy-web/dist`, both required unless `--build` runs `./release`
  first. `--build` implies `--from-build`. `INSTALL_RELEASE_DIR` installs an
  already-extracted release with no download and is an error together with `--from-build`.
- A platform the release holds no binary for (macOS, another OS, or a CPU with no
  published asset, in either mode) exits 1 before anything is downloaded or written:
  `error: no GitHub release binary available for this platform (<os>/<arch>)`, what the
  release publishes, and help text naming the exact `./install <mode> --from-build --build`
  and `./install <mode> --from-build` commands for the refused mode (`install`'s
  `no_github_binary`).
- Covered by `packages/tddy-e2e/scripts/tests/install_script.rs` (both sources with
  distinct fixture contents, the source conflict, and the no-binary help for systemd,
  desktop and an unpublished CPU, via a fake `uname`) and by
  `verify_from_build_flag_support` in `packages/tddy-e2e/scripts/src/install_contract.rs`.
