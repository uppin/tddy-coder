import { describe, expect, test } from "bun:test";
import { join } from "node:path";
import { lockGaps, lockGapsOf, type Lock, type Manifest } from "./cargo-lock";

/**
 * Bazel builds with a Cargo.lock that lags the manifests: it resolves the rest itself and says nothing.
 * cargo's `--locked` refused that, so this does now.
 */

const ROOT: Manifest = { workspace: { package: { version: "0.1.0" }, dependencies: { serde: { version: "1.0.100" } } } };
const aMember = (sections: Partial<Manifest> = {}): Manifest => ({ package: { name: "app", version: { workspace: true } }, ...sections });
const aLock = (dependencies: string[], ...crates: [name: string, version: string, dependencies?: string[]][]): Lock => ({
  package: [
    { name: "app", version: "0.1.0", dependencies },
    ...crates.map(([name, version, needs]) => ({ name, version, source: "registry+https://github.com/rust-lang/crates.io-index", dependencies: needs })),
  ],
});

describe("a lock file that matches the manifests", () => {
  test("has no gap, whatever section or form names the dependency", () => {
    // Given
    const member = aMember({
      dependencies: { serde: { workspace: true }, json: { version: "1", package: "serde_json" } },
      "dev-dependencies": { rand: ">=0.8, <0.10" },
      target: { "cfg(unix)": { dependencies: { toml: "0.9" } } },
    });
    const lock = aLock(["rand 0.9.1", "serde", "serde_json", "toml"], ["serde", "1.0.200"], ["serde_json", "1.0.9", ["serde", "rand 0.8.5"]], ["rand", "0.9.1"], ["rand", "0.8.5"], ["toml", "0.9.12+spec-1.1.0"]);

    // Then
    expect(lockGaps(ROOT, [member], lock)).toEqual([]);
  });
});

describe("a lock file that lags the manifests", () => {
  const serde = { dependencies: { serde: "1" } };

  test.each<[string, Manifest, Lock, string]>([
    ["a new member", aMember(), { package: [] }, "app: has no entry"],
    ["a new version of a member", { package: { name: "app", version: "0.2.0" } }, aLock([]), "app: is 0.2.0, the entry says 0.1.0"],
    ["an added dependency", aMember(serde), aLock([]), "app: needs serde, the entry does not list it"],
    ["an upgraded dependency", aMember({ dependencies: { serde: "2" } }), aLock(["serde"], ["serde", "1.0.200"]), "app: needs serde 2, the lock file has 1.0.200"],
    ["a dropped dependency", aMember(), aLock(["serde"], ["serde", "1.0.200"]), "app: the entry lists serde, the manifest does not"],
    ["a crate whose own dependency is missing", aMember(serde), aLock(["serde"], ["serde", "1.0.200", ["serde_core"]]), "serde: names serde_core, which has no entry"],
    ["a crate nothing needs any more", aMember(serde), aLock(["serde"], ["serde", "1.0.200"], ["rand", "0.9.1"]), "rand 0.9.1: nothing needs it"],
  ])("%s", (_change, member, lock, gap) => {
    expect(lockGaps(ROOT, [member], lock)).toEqual([gap]);
  });
});

test("this repository's Cargo.lock matches its manifests", () => {
  // When
  const { members, gaps } = lockGapsOf(join(import.meta.dir, ".."));

  // Then
  expect(members).toContain("tddy-core");
  expect(members).toContain("tddy-desktop");
  expect(gaps).toEqual([]);
});
