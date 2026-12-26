# 2026-12-26 — The snapshot tarball's binaries are runnable as unpacked

The `tddy-snapshot-<triple>.tar.gz` assets hold every binary with mode 755, so no `chmod` is needed after
unpacking. The release notes give the glibc floor of the command-line binaries and, separately, the
desktop bundles' (Ubuntu 22.04's 2.35). See [snapshot-release.md](../snapshot-release.md).
