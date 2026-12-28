import { describe, expect, test } from "bun:test";
import { Glob } from "bun";
import { existsSync } from "node:fs";
import { join } from "node:path";

/**
 * tddy-web is the wiring package: the app entry, the app composition (`app/`), routing, the shell and
 * the `*AppPage` pages that place a package's screen in it. Feature components live in their packages.
 */

const SRC = import.meta.dir;
const WIRING = [
  /^app\//,
  /^routing\//,
  /^components\/shell\//,
  /(^|\/)[A-Za-z]+AppPage\.tsx$/,
  /^index\.tsx$/,
  /^index\.css$/,
  /^buildId\.ts$/,
  /^test-utils\//,
  // The package's own ambient types, written by hand.
  /^(vite-env|debug)\.d\.ts$/,
  /\.test\.tsx?$/,
];

/** A declaration the build emitted beside the source it declares: `x.d.ts` with a sibling `x.ts` or
 *  `x.tsx`. A declaration written by hand is judged like any other source. */
function emittedDeclaration(file: string): boolean {
  if (!/\.d\.ts$/.test(file)) return false;
  const source = file.replace(/\.d\.ts$/, "");
  return existsSync(join(SRC, `${source}.ts`)) || existsSync(join(SRC, `${source}.tsx`));
}

describe("tddy-web is wiring only", () => {
  test("holds no feature component or feature module", () => {
    // When
    const features = [...new Glob("**/*.{ts,tsx,css}").scanSync(SRC)]
      .filter((f) => !emittedDeclaration(f))
      .filter((f) => !WIRING.some((rule) => rule.test(f)));

    // Then
    expect(features.sort()).toEqual([]);
  });

  test("composes the app through the app container", () => {
    // Given
    const entry = Bun.file(join(SRC, "index.tsx"));

    // When
    const source = entry.text();

    // Then
    return source.then((text) => expect(text).toMatch(/composeApp\(\s*appHandler\(/));
  });
});
