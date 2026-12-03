# Initial Discovery: Linux desktop app in the snapshot (#snapshot 4/4)

**Changeset**: [2026-12-04-snapshot-desktop-linux.md](./2026-12-04-snapshot-desktop-linux.md)
**Date**: 2026-12-04
**Passes**: 1

## Combined Conclusions

- **`tddy-desktop` is a workspace member** (`Cargo.toml:129`, `packages/tddy-desktop/src-tauri`),
  so CI's `cargo build --workspace` already compiles it on Linux x86_64 and arm64. The TODO's
  "cargo build --workspace and CI on Linux" item is therefore answered; the `deb`/`appimage` bundle
  targets and a running Linux app remain unverified.
- **A plain `cargo build` is not the shippable app.** `tauri build` builds the binary with the
  frontend embedded (`build.frontendDist` = `../../tddy-web/dist`, read, not built — `release`
  builds the web bundle first for this reason) and then bundles. `tauri.conf.json` lists targets
  `app`, `dmg`, `deb`, `appimage`; on Linux `./release --desktop --installers` builds `deb` +
  `appimage`. Product name `Tddy Desktop`, version `0.1.0`.
- **The dev shell carries the Linux webview stack** (`flake.nix:74-83`: `webkitgtk_4_1`,
  `libsoup_3`, `gtk3`, `librsvg`). A binary linked there links nix's WebKitGTK; patchelf can repoint
  the interpreter but the `.deb` would then depend on the host's `libwebkit2gtk-4.1-0` matching
  nix's ABI, and an AppImage built by linuxdeploy would bundle nix-store libraries next to the
  host's glibc. Tauri's documented CI path builds on an Ubuntu runner with apt's
  `libwebkit2gtk-4.1-dev` instead.
- **`bun run desktop:build`** = `bun run --filter tddy-desktop build` = `tauri build`.
- Node 3's publisher uploads `snapshotAssetNames(PLATFORMS)` + `SHA256SUMS`, requires
  `REQUIRED_CHECKS` + `SNAPSHOT_CHECKS` (extendable), and downloads per-platform artifacts.

## Exploration 1

### Sequence

1. `ls packages/tddy-desktop/src-tauri/`; parsed `tauri.conf.json` (productName, version,
   bundle.targets, build.frontendDist).
2. `grep -n -iE 'webkit|gtk|libsoup|appindicator|librsvg' flake.nix` → lines 74–83.
3. `grep -n desktop:build package.json` → `bun run --filter tddy-desktop build`; tddy-desktop's
   `build` script is `tauri build`.
4. `grep -n tddy-desktop Cargo.toml` → member at line 129.
5. Read the TODO `2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md` § Verification
   still owed.

### Findings

See Combined Conclusions.
