import { describe, expect, test } from "bun:test";
import { splitIntoShards } from "./bazel-shards";

/** The `Bazel` check's shards: every selected target in exactly one, a package never split. */

/** The lines of a package with `tests` test targets. */
const aPackage = (name: string, tests: number) => [
  `build //packages/${name}:${name}`,
  ...Array.from({ length: tests }, (_, i) => `test //packages/${name}:test-${i}`),
];

const testsIn = (shard: string[]) => shard.filter((line) => line.startsWith("test ")).length;

describe("splitIntoShards", () => {
  test("puts every line in exactly one shard", () => {
    // Given
    const selection = [...aPackage("tddy-core", 5), ...aPackage("tddy-vm", 3), ...aPackage("tddy-bsp", 1)];

    // When
    const shards = splitIntoShards(selection, 2);

    // Then
    expect(shards).toHaveLength(2);
    expect(shards.flat().sort()).toEqual([...selection].sort());
  });

  test("keeps a package's targets together", () => {
    // Given
    const vm = aPackage("tddy-vm", 3);
    const selection = [...aPackage("tddy-core", 5), ...vm];

    // When
    const shards = splitIntoShards(selection, 2);

    // Then
    expect(shards).toContainEqual(vm);
  });

  test("deals the heaviest package first, to the shard with the fewest tests", () => {
    // Given
    const selection = [
      ...aPackage("tddy-bsp", 2),
      ...aPackage("tddy-lsp", 3),
      ...aPackage("tddy-core", 6),
      ...aPackage("tddy-vm", 1),
    ];

    // When
    const shards = splitIntoShards(selection, 2);

    // Then
    expect(shards.map(testsIn)).toEqual([6, 6]);
  });

  test("splits one selection the same way whatever order it arrives in", () => {
    // Given
    const packages = [aPackage("tddy-core", 2), aPackage("tddy-vm", 2), aPackage("tddy-bsp", 2)];

    // When
    const forwards = splitIntoShards(packages.flat(), 2);
    const backwards = splitIntoShards([...packages].reverse().flat(), 2);

    // Then
    expect(backwards).toEqual(forwards);
  });

  test("leaves shards empty when there are fewer packages than shards", () => {
    // Given
    const selection = aPackage("tddy-core", 2);

    // When
    const shards = splitIntoShards(selection, 3);

    // Then
    expect(shards).toEqual([selection, [], []]);
  });

  test("keeps a non-hermetic test's capability with its label", () => {
    // Given
    const selection = ["nonhermetic-test cgroups //packages/tddy-sandbox-cgroups:nonhermetic-test-jail"];

    // When
    const shards = splitIntoShards(selection, 1);

    // Then
    expect(shards).toEqual([selection]);
  });
});
