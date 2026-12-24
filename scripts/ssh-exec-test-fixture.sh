#!/usr/bin/env bash
# Prepare the buildbox SSH exec fixture for acceptance tests (engine, core, daemon).
set -euo pipefail

_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
_tddy_root="$(cd "$_script_dir/.." && pwd)"
export TDDY_SSH_EXEC_FIXTURE_ROOT="${TDDY_SSH_EXEC_FIXTURE_ROOT:-$_tddy_root/packages/tddy-tool-engine/tests/fixtures/buildbox-root}"
export TDDY_REAL_SSH="${TDDY_REAL_SSH:-$(command -v ssh)}"

_fixture_bin="$_tddy_root/packages/tddy-tool-engine/tests/fixtures/bin"
chmod +x "$_fixture_bin/ssh" "$_fixture_bin/git" 2>/dev/null || true
export PATH="$_fixture_bin:$PATH"
# The fixture repo is built with the stub: TDDY_GIT_BIN when set (./test exports it before
# sourcing this), else the checkout's just-built stub. Only a shell with neither — before the
# first build on a fresh worktree — falls back to host git for this one-time bootstrap.
_fixture_git="${TDDY_GIT_BIN:-}"
if [[ -z "$_fixture_git" && -x "$_tddy_root/target/debug/tddy-git-stub" ]]; then
  _fixture_git="$_tddy_root/target/debug/tddy-git-stub"
fi
if [[ -z "$_fixture_git" ]]; then
  _fixture_git="$(PATH="$(echo "$PATH" | tr ':' '\n' | grep -v "$_fixture_bin" | tr '\n' ':' | sed 's/:$//')" command -v git)"
fi
_sess_dir="$TDDY_SSH_EXEC_FIXTURE_ROOT/home/dev/repo/.worktrees/sess"
mkdir -p "$_sess_dir"
printf '%s' 'from-the-target' >"$_sess_dir/hello.txt"
if [[ ! -d "$_sess_dir/.git" ]]; then
  "$_fixture_git" -C "$_sess_dir" init -q
  "$_fixture_git" -C "$_sess_dir" add hello.txt
  "$_fixture_git" -C "$_sess_dir" -c user.email=tddy-fixture@test -c user.name=tddy-fixture commit -qm init
fi
