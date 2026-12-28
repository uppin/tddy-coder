import { describe, expect, test } from "bun:test";
import { join } from "node:path";
import { type CiPackage, planOutputs, planShard, RUST_BACKED, readCiPackages } from "./web-ci";

const REPO_ROOT = join(import.meta.dir, "..");

function pkg(name: string, extra: Partial<CiPackage> = {}): CiPackage {
  return { name, dir: `packages/${name}`, scripts: new Set(["test:ci"]), needs: [], componentSpecs: [], ...extra };
}

describe("planShard", () => {
  test("deals unit suites whole by package and component specs one by one", () => {
    // Given
    const packages = [
      pkg("tddy-rust-typescript-tests", { componentSpecs: [] }),
      pkg("tddy-livekit-rpc-web", { componentSpecs: ["cypress/component/1.cy.tsx", "cypress/component/2.cy.tsx"] }),
    ];
    const affected = new Set(["tddy-rust-typescript-tests", "tddy-livekit-rpc-web"]);

    // When
    const shards = [1, 2].map((s) => planShard(packages, affected, s, 2));

    // Then
    expect(shards.map((s) => s.unit)).toEqual([["tddy-livekit-rpc-web"], ["tddy-rust-typescript-tests"]]);
    expect(shards.map((s) => s.component)).toEqual([
      { "tddy-livekit-rpc-web": ["cypress/component/1.cy.tsx"] },
      { "tddy-livekit-rpc-web": ["cypress/component/2.cy.tsx"] },
    ]);
  });

  test("a package whose suites Bazel runs contributes nothing", () => {
    // Given
    const packages = [pkg("tddy-ui-web", { componentSpecs: ["cypress/component/1.cy.tsx"] })];

    // When
    const plan = planShard(packages, new Set(["tddy-ui-web"]), 1, 1);

    // Then
    expect(plan).toEqual({ shard: 1, of: 1, unit: [], component: {}, needs: [] });
  });

  test("every affected suite of the rust-backed packages lands in exactly one shard", () => {
    // Given
    const packages = readCiPackages(REPO_ROOT);
    const all = new Set(packages.map((p) => p.name));

    // When
    const shards = [1, 2, 3].map((s) => planShard(packages, all, s, 3));

    // Then
    const units = shards.flatMap((s) => s.unit).sort();
    const specs = shards.flatMap((s) => Object.entries(s.component).flatMap(([p, xs]) => xs.map((x) => `${p}/${x}`)));
    expect(units).toEqual(packages.filter((p) => p.scripts.has("test:ci") && RUST_BACKED.includes(p.name as any)).map((p) => p.name).sort());
    expect(new Set(specs).size).toBe(specs.length);
    expect(specs.length).toBe(packages.filter((p) => RUST_BACKED.includes(p.name as any)).reduce((n, p) => n + p.componentSpecs.length, 0));
  });

  test("an unaffected package contributes nothing and a shard with nothing to run is not affected", () => {
    // Given
    const packages = [pkg("a", { needs: ["tddy-coder"] }), pkg("b")];

    // When
    const plan = planShard(packages, new Set(["b"]), 2, 3);

    // Then
    expect(plan).toEqual({ shard: 2, of: 3, unit: [], component: {}, needs: [] });
    expect(planOutputs(plan)).toContain("affected=false");
  });

  test("a shard needs only what its own share needs", () => {
    // Given
    const packages = [
      pkg("tddy-rust-typescript-tests", { needs: ["tddy-coder"] }),
      pkg("tddy-livekit-rpc-web", { needs: ["livekit-image"] }),
    ];

    // When
    const first = planShard(packages, new Set(["tddy-rust-typescript-tests", "tddy-livekit-rpc-web"]), 1, 2);

    // Then — the sorted packages deal whole by index: the livekit one to shard 1, the
    // rust-typescript one to shard 2.
    expect(first.needs).toEqual(["livekit-image"]);
    expect(planOutputs(first)).toEqual(
      expect.arrayContaining(["affected=true", "cypress=false", "needs-tddy-coder=false", "needs-livekit-image=true"]),
    );
  });

  test("rejects a shard outside 1..of", () => {
    expect(() => planShard([], new Set(), 4, 3)).toThrow();
  });
});
