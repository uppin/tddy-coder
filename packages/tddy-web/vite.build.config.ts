/**
 * The config of `bun run build`: `vite.config.ts` plus a build id with the time of the build. It is a
 * config of its own because the Bazel build, the dev server and Cypress load `vite.config.ts`, and a
 * time there would make the Bazel bundle differ from one build to the next.
 */
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, mergeConfig } from "vite";
import { buildIdPlugin } from "./scripts/build-id-plugin";
import config from "./vite.config";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig(
  mergeConfig(config, { plugins: [buildIdPlugin(path.resolve(__dirname, "src/buildId.ts"), new Date())] }),
);
