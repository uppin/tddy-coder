# 2026-12-04 — The snapshot carries the Linux desktop app

**Type:** Feature
**Stack:** #snapshot 4/4 — [PR #1116](https://github.com/uppin/tddy-coder/pull/1116) (branch `feature/snapshot/desktop-linux`, based on #1115; wraps the stack PRD)

The first Linux desktop bundles anyone can download: after a green master push,
the `snapshot` pre-release carries `tddy-desktop-snapshot-amd64.deb`,
`tddy-desktop-snapshot-x86_64.AppImage`, `tddy-desktop-snapshot-arm64.deb` and
`tddy-desktop-snapshot-aarch64.AppImage`, built from the same green commit as
the rest of the snapshot and covered by `SHA256SUMS`.

## What changed

- **CI builds the desktop app per platform, release runs only.** `Snapshot
  desktop (<triple>)` jobs on `ubuntu-22.04` / `ubuntu-22.04-arm` run
  `tauri build --bundles deb,appimage` — the same call
  `./release --desktop --installers` makes — and upload one 1-day artifact per
  platform renamed to the stable asset names. AppImage bundling runs with
  `APPIMAGE_EXTRACT_AND_RUN=1` (no FUSE on a runner).
- **The build environment is deliberately outside nix** (option A, operator
  decision 2026-12-04). The app links WebKitGTK/GTK: built in the nix dev
  shell it would link nix's WebKitGTK, making the `.deb` depend on the host's
  `libwebkit2gtk-4.1-0` matching nix's ABI and the AppImage bundle nix-store
  libraries beside the host glibc. With apt's `libwebkit2gtk-4.1-dev` the
  `.deb` depends on the distro's own 4.1 package and the AppImage bundles a
  coherent Ubuntu 22.04 stack; the glibc floor is 22.04's 2.35. rustup's
  stable matches the dev shell's pin (`flake.nix`:
  `rust-bin.stable.latest`), LiveKit's prebuilt libwebrtc comes from the same
  Actions cache, and bun installs the pinned `@tauri-apps/cli`.
- **The embedded dashboard is the publisher's bundle, not a rebuild.** The app
  embeds `tddy-web/dist` at build time (`frontendDist` reads it), so the job
  waits for the Web workflow's run of the same commit and downloads its
  `tddy-web-dist` artifact — one coherent commit per snapshot: what is inside
  the app is exactly what `tddy-web-snapshot.tar.gz` ships. A red Web run
  fails the desktop job instead of publishing an app whose dashboard never
  went green.
- **The publisher requires and ships the desktop assets.** `DESKTOP_CHECKS`
  (one `Snapshot desktop (<triple>)` per platform) is appended to
  `SNAPSHOT_CHECKS`, so `publishDecision` refuses a master push whose desktop
  checks are missing, unfinished or red without any edit to its rules; and
  `desktopAssetNames` names the four assets, which `snapshot.yml` downloads
  from the CI run, checksums into `SHA256SUMS` and uploads beside node 3's.
- **No change** to the desktop app's code, its Tauri config targets, or
  `./release`.

The full behaviour — assets, checks, the dry run — is documented in
[snapshot-release.md](../../ft/build/snapshot-release.md) (the wrapped stack
PRD) and
[docs/dev/guides/ci.md § Snapshot release](../../dev/guides/ci.md#snapshot-release).

## Known deferred

- macOS desktop bundles (`.app`/`.dmg`) are not built or shipped (operator
  decision, follow-up TODO).
- The bundles are proven by building them in CI; launching the Linux app
  (window, webview, IPC) stays unverified — narrowed, not closed, in the
  [desktop TODO](../../dev/todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md).
- The dry-run rehearsal of the desktop jobs on a master dispatch and the first
  real publish with desktop assets inspected (install the `.deb` on Ubuntu
  22.04/24.04 and launch) are operator-sequenced.
