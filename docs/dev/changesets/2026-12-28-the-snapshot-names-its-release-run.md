# 2026-12-28 — The snapshot publisher names its release run before that run has finished

**Type:** Fix

The publisher that the Bazel run of 95f95631f started asked for a *successful* release run and got none, 48 seconds
before that run finished. A minute later its decision found every check green and published, without a run to take
the binaries from: "Fetching artifact list for workflow run NaN". The next publisher, started by the release run itself,
does the work, but the red run stood on master.

`snapshot.yml` looks the release run up by commit whatever its state. Whether it is green stays the decision's
question. `scripts/snapshot-workflow.test.ts` runs the step against a release run that is still going.
