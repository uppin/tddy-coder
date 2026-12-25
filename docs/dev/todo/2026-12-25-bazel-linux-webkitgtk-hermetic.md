# 2026-12-25 — tddy-desktop links host WebKitGTK; hermetic delivery deferred

**Category:** Future enhancement
**Source:** PR `#1369` (`feature/bazel-rust-3/hermetic-cc-toolchain`, workspace `*-sys` / `pkg-config` sweep)

## Why it was deferred

The workspace-wide `Cargo.lock` sweep for `pkg-config` / `system-deps` callers identified **21 `Cargo.lock` entries (18 unique crates)** from the Tauri/GTK3/WebKit2GTK/X11/D-Bus stack:

- `atk-sys-0.18.2` (`system-deps`)
- `cairo-sys-rs-0.18.2` (`system-deps`)
- `gdk-pixbuf-sys-0.18.0` (`system-deps`)
- `gdk-sys-0.18.2` (`pkg-config`, `system-deps`)
- `gdkwayland-sys-0.18.2` (`pkg-config`, `system-deps`)
- `gdkx11-sys-0.18.2` (`system-deps`)
- `gio-sys-0.18.1`, `gio-sys-0.21.5` (`system-deps`)
- `glib-sys-0.18.1`, `glib-sys-0.21.5` (`system-deps`)
- `gobject-sys-0.18.0`, `gobject-sys-0.21.5` (`system-deps`)
- `gtk-0.18.2` (`pkg-config`)
- `gtk-sys-0.18.2` (`system-deps`)
- `javascriptcore-rs-sys-1.1.1` (`system-deps`)
- `libdbus-sys-0.2.7` (`pkg-config`)
- `pango-sys-0.18.0` (`system-deps`)
- `soup3-sys-0.5.0` (`system-deps`)
- `webkit2gtk-sys-2.0.2` (`pkg-config`, `system-deps`)
- `x11-2.21.0` (`pkg-config`)
- `x11-dl-2.21.0` (`pkg-config`)

Reverse-dependency tracing over `Cargo.lock` confirms that **all 21 entries are reached only by `packages/tddy-desktop`**. Nothing in `#1369`'s scope (`tddy-livekit`, `tddy-livekit-screen-capture`, `tools/flat-dependencies`) or in `//packages/tddy-e2e:all` reaches any of them (only the `0.18` versions appear in `@crates`, and `tddy-desktop` is not yet on Bazel).

Chromium's pinned `debian_bullseye_{amd64,arm64}` sysroot (`//bazel:linux_sysroot`) already contains GTK3, GLib, Cairo, Pango, GDK-Pixbuf, ATK, D-Bus, X11, XKB, and ALSA headers and libraries, but does **not** include `webkit2gtk-4.1`, `libsoup-3.0`, or `javascriptcoregtk-4.1`. Delivering the heavyweight WebKitGTK/libsoup3/JavaScriptCoreGTK stack hermetically through Bazel is intentionally deferred out of `#1369` and left to `#1348` (or a follow-up PR if Linux `tddy-desktop` moves onto Bazel).

## What would close it

Either deliver pinned `webkit2gtk-4.1` / `libsoup-3.0` / `javascriptcoregtk-4.1` (plus `SYSTEM_DEPS_*_NO_PKG_CONFIG=1` annotations for the 18 crates above against `//bazel:linux_sysroot`) when `#1348` brings `tddy-desktop` onto Bazel on Linux, or tag the Linux `tddy-desktop` target as host-linked / non-hermetic with an explicit documented requirement.
