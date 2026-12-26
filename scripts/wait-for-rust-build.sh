#!/usr/bin/env bash
# Wait for the binaries CI's `Rust build` made of a commit, and download the
# `tddy-dist` artifact it published:
#
#   scripts/wait-for-rust-build.sh <head-sha> <event> <directory>
#
# The VM chain leg runs in a different workflow, so there is no `needs` edge to
# wait on and `actions/download-artifact` cannot see a sibling run. The
# alternative, `workflow_run`, GitHub always takes from the default branch: the
# file could not be changed and tested from a PR, and its runs do not surface
# in the PR's checks.
#
# The limit is not a total; it is an hour since the build was last seen before
# running. A build queued for a runner is waited for however long the queue
# takes — the caller's timeout-minutes ends that wait — a build that has been
# running for an hour fails, and an hour in which no run of the commit builds
# fails too. A queued build is polled at double the cadence: nothing about the
# wait depends on noticing promptly that it started, so the host running this
# is not spending a `gh` call every half minute on a queue.

set -euo pipefail

sha=$1
event=$2
dist=$3

# State of a run's `Rust build`: `absent` when the run finished and never had
# the job; empty when it is still running and has not reached it yet, so it
# may still build; otherwise `status/conclusion`.
build_state() {
  gh run view "$1" --json status,jobs --jq '
    [.jobs[] | select(.name=="Rust build")][0] as $job
    | if $job == null then (if .status == "completed" then "absent" else "" end)
      else "\($job.status)/\($job.conclusion // "-")" end'
}

# The CI run of the same trigger being waited on. Candidates are tried
# newest-first and the first that builds (or may still) is the one waited on.
# Passed over:
# - a cancelled run — the stale twin of the same trigger a draft-gate race
#   leaves behind, whose `Rust build` never completes;
# - a run whose `Rust build` was skipped or that finished without one — the
#   `ready_for_review` run of a PR readied after its push, newer than the
#   push's and skipping every Rust job.
tracked=""
build=""
running_since=""
last_seen=""
interval=30
start=$(date +%s)

while :; do
  now=$(date +%s)

  # While the run it waits on is still building, only it is watched: it can be
  # replaced by a newer run of the same commit only once it stops building,
  # and re-listing the candidates every poll doubles the calls of a wait that
  # lasts hours.
  if [ -n "$tracked" ]; then
    state=$(build_state "$tracked")
    case "$state" in
      completed/success)
        gh run download "$tracked" --name tddy-dist --dir "$dist"
        ls -la "$dist"
        exit 0
        ;;
      completed/cancelled)
        # The run was cancelled while it was still the newest candidate (its
        # conclusion lands after its jobs'): a newer run for this commit
        # replaced it. Keep waiting for that one rather than failing.
        echo "Rust build in run $tracked was cancelled; looking for the run that replaced it…"
        tracked=""
        running_since=""
        interval=30
        ;;
      completed/*)
        echo "::error::CI's Rust build for $sha ended $state — nothing to deploy."
        exit 1
        ;;
      absent)
        # The run finished and never had the job after all; selection below
        # says so and looks at the other candidates.
        tracked=""
        ;;
      in_progress/*)
        build=$state
        last_seen=$now
        running_since=${running_since:-$now}
        interval=30
        ;;
      *)
        build=$state
        last_seen=$now
        running_since=""
        interval=60
        ;;
    esac
  fi

  if [ -z "$tracked" ]; then
    interval=30
    candidates=$(gh run list --commit "$sha" --workflow CI --event "$event" --limit 10 \
                   --json databaseId,conclusion \
                   --jq '.[] | select(.conclusion != "cancelled") | .databaseId')
    for candidate in $candidates; do
      state=$(build_state "$candidate")
      case "$state" in
        completed/skipped|absent)
          echo "CI run $candidate skipped its Rust build; not a candidate."
          ;;
        *)
          tracked=$candidate
          build=$state
          last_seen=$now
          case "$state" in
            in_progress/*) running_since=$now; interval=30 ;;
            *) running_since=""; interval=60 ;;
          esac
          break
          ;;
      esac
    done
  fi

  if [ -n "$tracked" ]; then
    echo "Rust build is ${build:-not started yet}; waiting…"
  else
    echo "no CI run for $sha that builds yet; waiting…"
  fi

  if [ -n "$running_since" ] && [ $((now - running_since)) -ge 3600 ]; then
    echo "::error::CI's Rust build for $sha has been running for an hour."
    exit 1
  fi
  if [ $((now - ${last_seen:-$start})) -ge 3600 ]; then
    echo "::error::No CI run for $sha builds it."
    exit 1
  fi
  sleep "$interval"
done
