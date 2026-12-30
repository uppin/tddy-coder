#!/usr/bin/env bash
# Repin Cargo.lock through Bazel, and only through Bazel: run as
#
#   scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin [-- <repin-value>]
#
# rules_rust 0.75's crate.from_cargo extension generates no repin target of its own
# for a spliced workspace (no @crates//:repin; that runnable form belongs to
# crates_vendor, which this workspace does not use). Its repin mechanism is the
# CARGO_BAZEL_REPIN environment variable read by the crate extension: with it
# set, splicing re-resolves the manifests and the generator writes the resolved
# lock back over the workspace Cargo.lock (crate_universe's
# skip_cargo_lockfile_overwrite is unset here). Bazel 9 has no `sync` command,
# so a fetch of the generated crates repository is what forces the extension to
# run. This script is that fetch, wrapped as a runnable target so the value is
# never exported by hand and no cargo binary is ever invoked directly.
#
# The optional argument is the repin value the extension understands:
# 1/true/workspace (the default) re-resolves the workspace as the manifests
# now stand; eager/full/all additionally takes every dependency to the newest
# version its requirement allows; <name> or <name>@<version> pins one package.
set -euo pipefail

root="${BUILD_WORKSPACE_DIRECTORY:-}"
if [[ -z "$root" ]]; then
  echo "crates-repin: BUILD_WORKSPACE_DIRECTORY is unset; run it with: scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin" >&2
  exit 1
fi

cd "$root"
exec "$root/scripts/bazel-run.sh" fetch --repo_env=CARGO_BAZEL_REPIN="${1:-1}" @crates//:all
