/**
 * The build id of a bundle `bun run build` makes: the time of the build. The plugin serves the module
 * `src/buildId.ts` itself, so the build writes nothing into the checkout. The Bazel build serves the
 * same module with an id of its own (bazel/web-bundle-driver.mjs).
 */
export function buildIdPlugin(buildIdModule: string, builtAt: Date) {
  const buildId = builtAt.toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const slashed = (path: string) => path.split("\\").join("/");
  return {
    name: "tddy:build-id",
    apply: "build" as const,
    enforce: "pre" as const,
    load(id: string) {
      if (slashed(id) !== slashed(buildIdModule)) return null;
      return `export const BUILD_ID = ${JSON.stringify(buildId)};\n`;
    },
  };
}
