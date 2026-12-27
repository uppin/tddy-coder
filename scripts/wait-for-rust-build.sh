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
# The limit is not a total; it is an hour since a `Rust build` of the commit
# was last seen queued — or not yet reached by a run still in progress — or
# since the build now running started. A queued build is waited for however
# long the queue takes (the caller's timeout-minutes ends that wait), the
# build that runs gets an hour, and an hour in which no run of the commit
# builds fails too.

set -euo pipefail

sha=$1
event=$2
dist=$3

# The CI run of the same trigger. Candidates are tried newest-first and the
# first that builds (or may still) is the one waited on. Passed over:
# - a cancelled run — the stale twin of the same trigger a draft-gate race
#   leaves behind, whose `Rust build` never completes;
# - a run whose `Rust build` was skipped or that finished without one — the
#   `ready_for_review` run of a PR readied after its push, newer than the
#   push's and skipping every Rust job.
run_id=""
build=""
seen_run=""
hour_from=$(date +%s)

while :; do
  now=$(date +%s)
  run_id=""
  build=""
  candidates=$(gh run list --commit "$sha" --workflow CI --event "$event" --limit 10 \
                 --json databaseId,conclusion \
                 --jq '.[] | select(.conclusion != "cancelled") | .databaseId')
  for candidate in $candidates; do
    # `absent`: the run finished and never had a `Rust build` job; empty: it is
    # still running and has not reached it yet, so it may still build.
    state=$(gh run view "$candidate" --json status,jobs --jq '
      [.jobs[] | select(.name=="Rust build (shipped)")][0] as $job
      | if $job == null then (if .status == "completed" then "absent" else "" end)
        else "\($job.status)/\($job.conclusion // "-")" end')
    case "$state" in
      completed/skipped|absent)
        echo "CI run $candidate skipped its Rust build; not a candidate."
        ;;
      *)
        run_id=$candidate
        build=$state
        break
        ;;
    esac
  done

  if [ -n "$run_id" ]; then
    case "$build" in
      completed/success)
        gh run download "$run_id" --name tddy-dist --dir "$dist"
        ls -la "$dist"
        exit 0
        ;;
      completed/cancelled)
        # The run was cancelled while it was still the newest candidate (its
        # conclusion lands after its jobs'): a newer run for this commit
        # replaced it. Keep waiting for that one rather than failing.
        echo "Rust build in run $run_id was cancelled; looking for the run that replaced it…"
        seen_run=""
        ;;
      completed/*)
        echo "::error::CI's Rust build for $sha ended $build — nothing to deploy."
        exit 1
        ;;
      in_progress/*)
        # The build's hour starts when it does, not when the wait did.
        if [ "$seen_run" != "$run_id" ]; then
          hour_from=$now
          seen_run=$run_id
        fi
        ;;
      *)
        # queued, or a run still in progress that has not reached its build
        hour_from=$now
        seen_run=""
        ;;
    esac
    echo "Rust build is ${build:-not started yet}; waiting…"
  else
    echo "no CI run for $sha that builds yet; waiting…"
  fi

  if [ $((now - hour_from)) -ge 3600 ]; then
    if [[ "$build" == in_progress/* ]]; then
      echo "::error::CI's Rust build for $sha has been running for an hour."
    else
      echo "::error::No CI run for $sha builds it."
    fi
    exit 1
  fi
  sleep 30
done
