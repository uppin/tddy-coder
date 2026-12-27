import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The two plugin variants that remain copies (MODULE.bazel) are pinned against what Cargo.lock
 * resolves. `native.existing_rule` returns a `select()` composite opaque, so the plugins'
 * production variants cannot be made from the generated rules the way `tauri` and `tauri-macros`
 * are; a dependency list that moves under them must fail a test instead of drifting silently.
 */

const ROOT = join(import.meta.dir, "..");
const moduleFile = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
const cargoLock = readFileSync(join(ROOT, "Cargo.lock"), "utf8");

/** The `[[package]]` name/version pairs of the workspace lock. */
const lockedPackages = new Set(
  [...cargoLock.matchAll(/^name = "([^"]+)"\nversion = "([^"]+)"/gm)].map(([, name, version]) => `${name}@${version}`),
);

/** The annotation content MODULE.bazel adds to one crate's generated BUILD file. */
const annotationOf = (crate: string) => {
  const start = moduleFile.indexOf(`        "${crate}": """`);
  expect(start).toBeGreaterThanOrEqual(0);
  const end = moduleFile.indexOf('""",', start);
  return moduleFile.slice(start, end);
};

/** `@crates__<crate>-<version>//:<target>` labels, split into their three parts. */
function crateLabelsOf(text: string): { crate: string; version: string; target: string }[] {
  // Both spellings the repository uses: the visible `@crates__…` and the canonical
  // `@@rules_rust++crate+crates__…` (`bazel/tauri_production.bzl` writes the canonical one).
  const normalized = text.replace(/@@[\w+]+\+\+crate\+crates__/g, "@crates__");
  return [...normalized.matchAll(/@crates__([\w.+-]+-(\d+\.\d+\.[\w.-]+?))\/\/:([\w-]+)/g)].map(
    ([, repo, version, target]) => ({ crate: repo.slice(0, repo.length - version.length - 1), version, target }),
  );
}

const COPIED_VARIANTS = ["tauri-plugin-notification", "tauri-plugin-opener"];

describe("the copied Tauri production variants", () => {
  test.each(COPIED_VARIANTS)("%s is still the copy the macro cannot make", (crate) => {
    // Then: a full rust_library rule, not a `tauri_production_variant` call.
    const annotation = annotationOf(crate);
    expect(annotation).toContain("rust_library(");
    expect(annotation).not.toContain("tauri_production_variant(");
  });

  test.each(COPIED_VARIANTS)("%s links the production tauri, never the development one", (crate) => {
    const annotation = annotationOf(crate);
    expect(annotation).toContain("tauri_production");
    expect(annotation).not.toMatch(/@crates__tauri-\d[^/]*\/\/:tauri\b/);
  });

  test.each(COPIED_VARIANTS)("every dependency of %s is a crate Cargo.lock resolves", (crate) => {
    // When
    const labels = crateLabelsOf(annotationOf(crate));

    // Then: non-empty, and each `<crate>@<version>` in the lock.
    expect(labels.length).toBeGreaterThan(0);
    expect(
      labels.filter(({ crate: name, version }) => !lockedPackages.has(`${name}@${version}`)),
    ).toEqual([]);
  });

  test.each(COPIED_VARIANTS)("%s is taken without features, which its copy would not follow", (crate) => {
    // When
    const manifest = readFileSync(join(ROOT, "packages/tddy-desktop/src-tauri/Cargo.toml"), "utf8");
    const requirement = manifest.match(new RegExp(`^${crate} = (.*)$`, "m"))?.[1];

    // Then: a bare version. A feature turned on here reaches the generated rule and not the copy.
    expect(requirement).toMatch(/^"[\d.]+"$/);
  });

  test("every crate the tauri swap maps is a crate Cargo.lock resolves at the mapped version", () => {
    // Given: the mapping bazel/tauri_production.bzl swaps by (the version is part of the label).
    const swap = readFileSync(join(ROOT, "bazel/tauri_production.bzl"), "utf8");

    // When
    const labels = crateLabelsOf(swap);

    // Then
    expect(labels.length).toBeGreaterThanOrEqual(3);
    expect(
      labels.filter(({ crate, version }) => !lockedPackages.has(`${crate}@${version}`)),
    ).toEqual([]);
  });

  test("tauri and tauri-macros are made from the generated rules, with no copied dependency list", () => {
    for (const crate of ["tauri", "tauri-macros"]) {
      const annotation = annotationOf(crate);
      expect(annotation).toContain("tauri_production_variant(");
      expect(annotation).not.toMatch(/@crates__\w/);
      expect(annotation).not.toContain("rust_library(");
      expect(annotation).not.toContain("rust_proc_macro(");
    }
  });
});
