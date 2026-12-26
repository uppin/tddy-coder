/**
 * Turns the logs of Bazel's Rust tests into one JUnit report with a case per Rust test. Bazel's own
 * `test.xml` has one case per target, which says that a suite failed and not which test.
 *
 *   bun scripts/bazel-junit.ts --testlogs "$(scripts/bazel-run.sh info bazel-testlogs)" --out junit.xml
 */

/** One test target's `test.log`, and whether Bazel says the target passed. */
export type TargetLog = { target: string; passed: boolean; log: string };

/**
 * The report: a `testsuite` per target, a `testcase` per line libtest printed (`test a::b ... ok`), its
 * captured output inside a `failure`, `skipped` for an ignored test. A target that failed without a
 * failed test (it crashed, timed out, or never ran) gets one failed case named after the target.
 */
export function junitOf(logs: TargetLog[]): string {
  // TODO(bazel-test-shards): implement
  throw new Error(`junitOf is not implemented (${logs.length} logs)`);
}
