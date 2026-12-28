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
