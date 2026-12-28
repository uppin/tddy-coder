# 2026-12-28 — The desktop bundling jobs take the AppImage tools from the cache
**Type:** Fix

The `Snapshot desktop (<triple>)` jobs downloaded `linuxdeploy`, its AppRun and its GTK plugin on every
master run. On 3a74e1348 `raw.githubusercontent.com` answered 503 for the plugin, the job failed, and
that commit got no snapshot.

Both jobs keep the three files in the Actions cache, under
`desktop-bundle-tools-<arch>-<hash of scripts/bundle-desktop.sh>`. The script holds the versions and the
checksums, so a new version is a new entry. It checks a file from the cache against its pinned sha256
as it checks a download. A run without an entry still downloads, and still fails when the server is down.
