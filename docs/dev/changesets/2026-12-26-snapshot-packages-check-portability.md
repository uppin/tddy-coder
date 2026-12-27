# 2026-12-26 — The snapshot packages check the binaries' portability and need no nix

**Type:** Architecture

**Affected packages:** none. CI workflows, root scripts, `docs/dev/guides/`, `docs/ft/build/`.

The two `Snapshot package (<triple>)` jobs package the binaries Bazel linked, as they are. They install no
nix and rewrite nothing.

- `scripts/check-portable-binary.sh --glibc-max <version> <binary>…` reads each file with `readelf`: the
  system's loader, no RPATH or RUNPATH, no library named by a path, no glibc symbol newer than the ceiling.
  It reports every fault and prints the highest glibc any binary needs, which becomes `glibc-floor.txt`.
  The jobs pass 2.31, the Bullseye sysroot Bazel links with. `scripts/downgrade-weak-glibc.py` is deleted.
- The tarball holds the binaries with mode 755. The artifact download restores no file mode, so the
  published tarball held them as 644, and the smoke accepted the resulting exit 126 without running any.
- The smoke runs the files extracted from the tarball. Exit 126, 127 and 128 or above fail it;
  `tddy-remote-git-repo` alone may answer 128, its exit for a command line that is not a git request.
- The release notes state the glibc floor of the command-line binaries, and that the desktop bundles need
  Ubuntu 22.04's 2.35.
- The jobs take `bun` from `oven-sh/setup-bun`, and `readelf`, `dpkg-deb`, `node`, `curl` and `tar` from
  the runner image.

See [ci.md](../guides/ci.md) and [snapshot-release.md](../../ft/build/snapshot-release.md).

## Not proven when this was written

- Neither `Snapshot package` job has run on a runner image. They run on master, or on a branch through a
  `profile=release` run of the CI workflow.
- No aarch64 binary was executed, only read with `readelf`.
- No publish was rehearsed: `snapshot.yml` with `dry_run` on the merged commit lists the assets.

What was run, on an x86_64 Linux host without nix: the x86_64 job's check, tarball and smoke steps
(Docker, Ubuntu 22.04 and 24.04) over a master release build's binaries (floor 2.25), and the CI script
tests.
