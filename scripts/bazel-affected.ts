/**
 * Which Bazel targets a pull request reaches — the selection behind the `Bazel` PR check
 * (docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-pr-checks.md, #bazel-rust-3 11/12).
 *
 * Modes:
 *   full      a changed path can change how every target builds (MODULE.bazel, bazel/, Cargo.lock, …)
 *             or the run is a dispatch: every target is selected — fail-closed
 *   affected  the targets whose inputs changed, plus every target that depends on them, transitively
 *   none      no changed path is an input of any Bazel target
 *
 * The graph is one `bazel query //... --output=streamed_jsonproto`; the reverse closure is computed
 * here, so the selection is a pure function testable without git, GitHub or Bazel.
 *
 * CLI (the `Bazel` job in .github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-affected.ts --master <ref> --head <sha> --query <jsonl> --out <list>
 *   bun scripts/bazel-affected.ts --all --query <jsonl> --out <list>
 *
 * writes the selection as a scripts/bazel-acceptance.sh list to <list> and prints `mode=<value>` and
 * `targets=<count>`, the lines the workflow appends to $GITHUB_OUTPUT.
 */

/** One changed path of the diff. `D` is a deletion; a rename arrives as a `D` of the old path and an `A` of the new. */
export type Change = { status: "A" | "M" | "D"; path: string };

/** A rule of the main repository as `bazel query` reports it. */
export type Rule = {
  /** `//pkg:name`, `//:name` for the root package */
  label: string;
  /** the rule class, e.g. `rust_library`, `rust_test`, `filegroup` */
  kind: string;
  tags: string[];
  /** every label the rule reads — `ruleInput`: rules and source files, main repo and external */
  inputs: string[];
};

export type Graph = {
  rules: Rule[];
  /** the main repository's packages, as paths (`packages/tddy-core`, `""` for the root) */
  packages: string[];
};

/** A test that needs a host capability Bazel's sandbox lacks: built, not run. */
export type NonhermeticTest = { tag: string; label: string };

export type Selection = {
  mode: "full" | "affected" | "none";
  /** why: the full-rebuild trigger, or a count of the seeds */
  reason: string;
  /** the labels the changes seeded (files and whole-package rules), sorted */
  seeds: string[];
  /** non-test targets to build, sorted */
  build: string[];
  /** hermetic test targets to build and run, sorted */
  test: string[];
  /** non-hermetic test targets to build only, sorted by label */
  nonhermetic: NonhermeticTest[];
};

/**
 * Why a changed path forces a full rebuild, or `null` when it does not. A path that can change how
 * every target builds — the module, the toolchain and macro files, the crate resolution, the
 * selection machinery itself — is a full rebuild.
 */
export function fullRebuildReason(path: string): string | null {
  throw new Error(`not implemented: fullRebuildReason(${path})`);
}

/** Read `bazel query //... --output=streamed_jsonproto` output into the graph. */
export function parseQueryJsonl(text: string): Graph {
  throw new Error(`not implemented: parseQueryJsonl(${text.length} bytes)`);
}

/** The selection for a change list over a graph; `all` selects every target (a dispatch). */
export function selectTargets(changes: Change[], graph: Graph, options: { all?: boolean } = {}): Selection {
  throw new Error(`not implemented: selectTargets(${changes.length} changes, ${graph.rules.length} rules, ${String(options.all)})`);
}

/** The selection as a scripts/bazel-acceptance.sh list. */
export function toAcceptanceList(selection: Selection): string {
  throw new Error(`not implemented: toAcceptanceList(${selection.mode})`);
}
