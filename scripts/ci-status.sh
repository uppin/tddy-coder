#!/usr/bin/env bash
# Report GitHub Actions CI status for a pull request, in a form an agent can act on.
#
#   scripts/ci-status.sh                 # current branch's PR: one line per check, plus test counts
#   scripts/ci-status.sh 396             # a specific PR number
#   scripts/ci-status.sh --failures      # also print failing test names and the tail of failing job logs
#   scripts/ci-status.sh 396 --failures
#   scripts/ci-status.sh --watch         # block until the run finishes, then report
#
# The test counts and the failing test names of CI's and Web's checks come from
# the check runs published by mikepenz/action-junit-report (see
# .github/workflows/ci.yml and .github/workflows/bazel-web.yml), so a red check tells
# you *which tests* failed without downloading or parsing any artifact. The
# Bazel test jobs publish no check run of their own: theirs come from the report
# each shard, and the jobs for the tests that need host tools or LiveKit, left as
# an artifact of a bazel.yml run on the head.
#
# A draft PR is not built (see docs/dev/guides/ci.md § Draft PRs): its checks
# report *skipped*, which is not green. The script says so up front. To build a
# draft, comment `#forcebuild` (gh pr comment <N> --body '#forcebuild') or mark
# it ready for review (gh pr ready <N>).
#
# Requires: gh, authenticated with at least the `repo` scope.
set -euo pipefail

PR=""
SHOW_FAILURES=0
WATCH=0

for arg in "$@"; do
  case "$arg" in
    --failures) SHOW_FAILURES=1 ;;
    --watch) WATCH=1 ;;
    -h | --help)
      awk 'NR>1 && /^#/ { sub(/^# ?/, ""); print; next } NR>1 { exit }' "$0"
      exit 0
      ;;
    [0-9]*) PR="$arg" ;;
    *)
      echo "unknown argument: $arg (try --help)" >&2
      exit 2
      ;;
  esac
done

command -v gh >/dev/null || {
  echo "gh is not installed" >&2
  exit 1
}

REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"

if [[ -z "$PR" ]]; then
  PR="$(gh pr view --json number -q .number 2>/dev/null)" || {
    echo "No PR for the current branch. Pass a PR number explicitly." >&2
    exit 1
  }
fi

SHA="$(gh pr view "$PR" --json headRefOid -q .headRefOid)"
TITLE="$(gh pr view "$PR" --json title -q .title)"
DRAFT="$(gh pr view "$PR" --json isDraft -q .isDraft)"

echo "PR #$PR  $TITLE"
echo "repo: $REPO   head: ${SHA:0:12}"
echo

if [[ "$DRAFT" == true ]]; then
  FORCED="$(gh api "repos/$REPO/issues/$PR/comments" --paginate \
    --jq '[.[] | select(.body | contains("#forcebuild"))] | length' | awk '{n += $1} END {print n + 0}')"
  if [[ "$FORCED" == 0 ]]; then
    echo "⚠️  DRAFT PR with no #forcebuild comment — CI does not build it. Skipped checks are NOT green."
    echo "    To build it: gh pr comment $PR --body '#forcebuild'   (or mark it ready: gh pr ready $PR)"
    echo
  else
    echo "Draft PR with a #forcebuild comment — CI builds it like a ready PR."
    echo
  fi
fi

if [[ "$WATCH" == 1 ]]; then
  # --watch exits non-zero when a check fails; that is a report, not an error here.
  gh pr checks "$PR" --watch || true
  echo
fi

echo "── checks ─────────────────────────────────────────────"
gh pr checks "$PR" || true
echo

# The junit-report action puts the pass/fail tally in the check run's output
# title, e.g. "3217 tests run, 3214 passed, 3 failed, 0 skipped".
echo "── test totals ────────────────────────────────────────"
gh api "repos/$REPO/commits/$SHA/check-runs" --paginate \
  --jq '.check_runs[] | select(.output.title != null) | "\(.name): \(.output.title)"' \
  || echo "(no check runs with test output yet)"

REPORTS="$(mktemp -d)"
trap 'rm -rf "$REPORTS"' EXIT
# A head can carry several Bazel runs: the pull request's own, whose checks it lists, and one that
# `#forcebuild` dispatched. On a draft the pull request's own run built nothing. So: the first run
# that has a report, the pull request's own before a dispatched one, newest first.
BAZEL_RUNS="$(gh api "repos/$REPO/actions/workflows/bazel.yml/runs?head_sha=$SHA&per_page=20" \
  --jq '.workflow_runs | sort_by(.event != "pull_request") | .[].id' || true)"
BAZEL_RUN=""
for run in $BAZEL_RUNS; do
  BAZEL_RUN="${BAZEL_RUN:-$run}"
  # No artifact yet is an error to gh, and only means no test job of that run has finished.
  if gh run download "$run" --repo "$REPO" --pattern 'bazel-report-*' --dir "$REPORTS" >/dev/null 2>&1; then
    BAZEL_RUN="$run"
    break
  fi
done
SHARD_REPORTS="$(find "$REPORTS" -name 'shard-*.txt' | sort)"
for report in $SHARD_REPORTS; do
  shard="$(basename "$report" .txt)"
  echo "Rust tests ${shard/-/ }: $(head -n 1 "$report")"
done
HOST_REPORT="$(find "$REPORTS" -name 'host-tools.txt')"
if [[ -n "$HOST_REPORT" ]]; then
  echo "Rust tests with host tools: $(head -n 1 "$HOST_REPORT")"
fi
LIVEKIT_REPORT="$(find "$REPORTS" -name 'livekit.txt')"
if [[ -n "$LIVEKIT_REPORT" ]]; then
  echo "Rust LiveKit e2e tests: $(head -n 1 "$LIVEKIT_REPORT")"
fi
if [[ -n "$BAZEL_RUN" && -z "$SHARD_REPORTS$HOST_REPORT$LIVEKIT_REPORT" ]]; then
  echo "(Bazel run $BAZEL_RUN: no shard report)"
fi
echo

if [[ "$SHOW_FAILURES" != 1 ]]; then
  echo "Re-run with --failures for failing test names and log tails."
  exit 0
fi

echo "── failing tests ──────────────────────────────────────"
for report in $SHARD_REPORTS $HOST_REPORT $LIVEKIT_REPORT; do
  tail -n +2 "$report"
done
# Each failed test becomes an annotation carrying its name, file, line and the
# assertion message.
FAILED_CHECK_IDS="$(gh api "repos/$REPO/commits/$SHA/check-runs" --paginate \
  --jq '.check_runs[] | select(.conclusion == "failure") | .id')"

if [[ -z "$FAILED_CHECK_IDS" ]]; then
  echo "(no failed check runs)"
else
  for id in $FAILED_CHECK_IDS; do
    gh api "repos/$REPO/check-runs/$id/annotations" --paginate \
      --jq '.[] | "\(.path):\(.start_line)  \(.title // "")\n\(.message)\n"' || true
  done
fi
echo

echo "── failing job logs (tail) ────────────────────────────"
RUN_IDS="$(gh api "repos/$REPO/actions/runs?head_sha=$SHA&per_page=20" \
  --jq '.workflow_runs[] | select(.conclusion == "failure") | .id')"

if [[ -z "$RUN_IDS" ]]; then
  echo "(no failed workflow runs)"
else
  for run in $RUN_IDS; do
    echo "--- run $run"
    # --log-failed prints only the steps that failed.
    gh run view "$run" --log-failed 2>/dev/null | tail -n 120 || true
    echo
  done
fi
