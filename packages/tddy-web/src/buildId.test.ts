import { describe, expect, test } from "bun:test";
import { buildIdPlugin } from "../scripts/build-id-plugin";

const MODULE = "/repo/packages/tddy-web/src/buildId.ts";
const EXPORTED_TIMESTAMP = /^export const BUILD_ID = "\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}";$/m;

describe("the build id plugin of `bun run build`", () => {
  test("serves the build id module with the time of the build", () => {
    // Given
    const plugin = buildIdPlugin(MODULE, new Date("2026-03-04T05:06:07.890Z"));

    // When
    const served = plugin.load(MODULE);

    // Then
    expect(served).toMatch(EXPORTED_TIMESTAMP);
    expect(served).toContain('"2026-03-04T05-06-07"');
  });

  test("leaves every other module alone", () => {
    // Given
    const plugin = buildIdPlugin(MODULE, new Date());

    // When
    const served = ["/repo/packages/tddy-web/src/index.tsx", "/repo/packages/tddy-ui-web/src/buildId.ts"].map((id) =>
      plugin.load(id),
    );

    // Then
    expect(served).toEqual([null, null]);
  });

  test("serves a bundle only, ahead of the other plugins", () => {
    // When
    const plugin = buildIdPlugin(MODULE, new Date());

    // Then
    expect([plugin.apply, plugin.enforce]).toEqual(["build", "pre"]);
  });
});
