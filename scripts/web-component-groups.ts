/**
 * Deals the Cypress component specs to groups. One group is one Bazel test: it starts Vite and the
 * browser once, so a group holds several specs, and never specs of two packages.
 */

/** Specs of one package that run in one Cypress process. */
export type SpecGroup = { package: string; index: number; specs: string[] };

/** The groups of `specs`, given as paths from the repository root. */
export function componentTestGroups(_specs: string[]): SpecGroup[] {
  // TODO(component-tests): implement
  throw new Error("componentTestGroups is not implemented");
}

/** How many jobs of the check `Web tests` run the groups. */
export const COMPONENT_SHARDS = 4;

/** The groups of each shard: every group in one of them, and about as many specs in each. */
export function dealToShards(_groups: SpecGroup[], _shards = COMPONENT_SHARDS): SpecGroup[][] {
  // TODO(component-tests): implement
  throw new Error("dealToShards is not implemented");
}

/**
 * The numbers, from 1, of the shards that hold a group of an affected package. A pull request starts
 * these and no other: one that reaches no web package starts none.
 */
export function shardsToRun(_groups: SpecGroup[], _affected: ReadonlySet<string>, _shards = COMPONENT_SHARDS): number[] {
  // TODO(component-tests): implement
  throw new Error("shardsToRun is not implemented");
}
