// What the dev server and the tests show. A bundle gets its own id from the build that makes it:
// bazel/web-bundle-driver.mjs (Bazel) or vite.build.config.ts (`bun run build`).
export const BUILD_ID = "development";
