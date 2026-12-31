// The Storybook dev server, started by `scripts/bazel-run.sh run //packages/tddy-storybook:dev`.
//
// The tools — Storybook, Vite, React and every npm package the stories reach — are Bazel's: the
// node_modules of the packages' `:code` in this js_binary's runfiles, on Bazel's pinned Node. The
// sources are the workspace's own files, never the copies in the runfiles, so an edit hot-reloads.
//
// The driver writes the Storybook configuration that joins the two (tmp/storybook-dev/config):
//   - the stories are the workspace's `packages/tddy-storybook/src/**/*.stories.tsx`;
//   - an import of a web package (`tddy-ui-web`, `tddy-client-web/testkit`) resolves through that
//     package's `exports` to its source in the workspace;
//   - an npm import from a workspace source resolves from the same package's node_modules in the
//     runfiles, and one that does not resolve there is an error — never the workspace's own
//     node_modules, which `bun install` writes and Bazel does not see.
//
// Arguments after `--` go to `storybook dev` (`-- -p 6007`); the defaults are port 6006 on 127.0.0.1
// with no browser opened.
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

function fail(message) {
  console.error(`storybook-dev: ${message}`);
  process.exit(2);
}

const workspace = process.env.BUILD_WORKSPACE_DIRECTORY;
if (!workspace) fail("BUILD_WORKSPACE_DIRECTORY is unset; start it with: scripts/bazel-run.sh run //packages/tddy-storybook:dev");
const runfilesRoot = process.env.JS_BINARY__RUNFILES;
if (!runfilesRoot) fail("JS_BINARY__RUNFILES is unset; this program runs as the js_binary //packages/tddy-storybook:dev");
const runfiles = join(runfilesRoot, "_main");
const storybookPackage = join(runfiles, "packages", "tddy-storybook");

/** The web packages of the workspace, by package name: their directory and their `exports`. */
function webPackages() {
  const packages = {};
  for (const dir of readdirSync(join(workspace, "packages"))) {
    const manifestPath = join(workspace, "packages", dir, "package.json");
    if (!existsSync(manifestPath)) continue;
    const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
    if (manifest.name && manifest.exports) packages[manifest.name] = { dir, exports: manifest.exports };
  }
  return packages;
}

/** The file of the command line of an npm package installed in the runfiles of tddy-storybook. */
function cliOf(name) {
  const manifestPath = createRequire(join(storybookPackage, "package.json")).resolve(`${name}/package.json`);
  const { bin } = JSON.parse(readFileSync(manifestPath, "utf8"));
  return join(dirname(manifestPath), typeof bin === "string" ? bin : bin[name]);
}

const fromStorybook = createRequire(join(storybookPackage, "package.json"));
const packageDirOf = (name) => dirname(fromStorybook.resolve(`${name}/package.json`));
// The output base holds the runfiles' real files (the npm store, the copies): Vite serves from there.
const realRunfiles = realpathSync(runfiles);
const outputBase = realRunfiles.slice(0, realRunfiles.indexOf("/execroot/") + 1) || realRunfiles;

const scratch = join(workspace, "tmp", "storybook-dev");
const configDir = join(scratch, "config");
mkdirSync(configDir, { recursive: true });
// Storybook keeps its caches in the node_modules/.cache of the nearest package: this one, so a run writes
// nothing into the workspace's own node_modules.
writeFileSync(join(scratch, "package.json"), '{ "name": "tddy-storybook-dev", "private": true, "type": "module" }\n');

const paths = {
  workspace,
  runfiles,
  storybookPackage,
  outputBase,
  cacheDir: join(scratch, "vite-cache"),
  stories: join(workspace, "packages", "tddy-storybook", "src"),
  framework: packageDirOf("@storybook/react-vite"),
  tailwind: fromStorybook.resolve("@tailwindcss/vite"),
  vite: fromStorybook.resolve("vite"),
  // The npm packages tddy-ui-web's theme imports from CSS. Vite resolves a CSS import by alias and its
  // own resolver only, so they are aliased to the same lookup the plugin below makes for scripts.
  cssPackages: ["tailwindcss", "tw-animate-css", "shadcn", "@fontsource-variable/geist"].map((name) => {
    const link = join(runfiles, "packages", "tddy-ui-web", "node_modules", name);
    if (!existsSync(link)) fail(`${link} is missing: tddy-ui-web's :code or the npm links no longer carry ${name}`);
    return name;
  }),
  webPackages: webPackages(),
  // The web packages the runfiles carry the \`:code\` of: the ones the stories reach.
  scannedPackages: Object.values(webPackages())
    .map(({ dir }) => dir)
    .filter((dir) => existsSync(join(runfiles, "packages", dir, "package.json"))),
};

writeFileSync(
  join(configDir, "main.mts"),
  `// Written by packages/tddy-storybook/dev/driver.mjs on every start; edit the driver, not this file.
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
// Through Storybook's own loader, which compiles TypeScript, as .storybook/main.ts imports it.
import { prebundledDeps } from ${JSON.stringify(join(workspace, "scripts", "vite-prebundle.ts"))};

const PATHS = ${JSON.stringify(paths, null, 2)};

/** The source file an \`exports\` entry maps a subpath of a web package to, if any. */
function exportOf(pkg: { dir: string; exports: Record<string, string> }, subpath: string): string | undefined {
  // Read into a name of its own: Storybook takes a config that indexes a package.json exports map for CommonJS.
  const exportMap = pkg.exports;
  const exact = exportMap[subpath];
  if (typeof exact === "string") return path.join(PATHS.workspace, "packages", pkg.dir, exact);
  for (const [key, target] of Object.entries(pkg.exports)) {
    if (!key.endsWith("*") || typeof target !== "string" || !subpath.startsWith(key.slice(0, -1))) continue;
    return path.join(PATHS.workspace, "packages", pkg.dir, target.replace("*", subpath.slice(key.length - 1)));
  }
  return undefined;
}

const packagesRoot = path.join(PATHS.workspace, "packages") + path.sep;

/** A workspace file's place in the runfiles, where its package's node_modules are. */
function twinOf(importer: string): string {
  return path.join(PATHS.runfiles, "packages", importer.slice(packagesRoot.length));
}

/** An npm import of a workspace source, resolved from its twin in the runfiles — or an error. */
async function fromRunfiles(ctx: any, source: string, importer: string) {
  const resolved = await ctx.resolve(source, twinOf(importer), { skipSelf: true });
  if (!resolved) ctx.error(\`\${source} (imported by \${importer}) is not among the npm packages Bazel gives that package\`);
  return resolved;
}

/** The file a stylesheet import names in an npm package of the importing workspace package's runfiles. */
function stylesheetOf(source: string, importer: string): string {
  const parts = source.split("/");
  const name = source.startsWith("@") ? parts.slice(0, 2).join("/") : parts[0];
  const subpath = "." + source.slice(name.length);
  const owner = importer.slice(packagesRoot.length).split(path.sep)[0];
  const dir = path.join(PATHS.runfiles, "packages", owner, "node_modules", name);
  if (!existsSync(path.join(dir, "package.json"))) {
    throw new Error(\`\${source} (imported by \${importer}) is not among the npm packages Bazel gives \${owner}\`);
  }
  const manifest = JSON.parse(readFileSync(path.join(dir, "package.json"), "utf8"));
  // An export's target under the conditions a stylesheet is resolved with.
  const pick = (target: any): string | undefined =>
    typeof target === "string" ? target : target && pick(target.style ?? target.default ?? target.import);
  let file: string | undefined;
  const exportMap = manifest.exports;
  if (exportMap) {
    file = pick(exportMap[subpath]);
    for (const [key, target] of Object.entries(manifest.exports)) {
      if (file) break;
      const star = key.indexOf("*");
      if (star < 0 || !subpath.startsWith(key.slice(0, star)) || !subpath.endsWith(key.slice(star + 1))) continue;
      file = pick(target)?.replace("*", subpath.slice(star, subpath.length - (key.length - star - 1)));
    }
  } else {
    file = subpath === "." ? manifest.style ?? manifest.main ?? "index.css" : subpath;
  }
  if (!file) throw new Error(\`\${source} (imported by \${importer}): \${name}'s package.json exports no stylesheet at \${subpath}\`);
  return path.join(dir, file);
}

/** Web packages to their workspace sources; npm packages from the runfiles of the importing package. */
function workspaceSources() {
  return {
    name: "tddy-storybook-dev-sources",
    enforce: "pre" as const,
    async resolveId(this: any, source: string, importer: string | undefined) {
      if (source.startsWith(".") || source.startsWith("/") || source.startsWith("\\0") || source.includes(":")) return null;
      const parts = source.split("/");
      const name = source.startsWith("@") ? parts.slice(0, 2).join("/") : parts[0];
      const subpath = "." + source.slice(name.length);
      const web = PATHS.webPackages[name];
      if (web) {
        const file = exportOf(web, subpath);
        if (!file) this.error(\`\${source}: \${name}'s package.json exports no \${subpath}\`);
        return file;
      }
      if (!importer || !importer.startsWith(packagesRoot)) return null;
      return fromRunfiles(this, source, importer);
    },
  };
}

const config = {
  framework: { name: PATHS.framework, options: {} },
  stories: [{ directory: PATHS.stories, files: "**/*.stories.@(ts|tsx)" }],
  addons: [],
  core: { allowedHosts: true, disableTelemetry: true },
  async viteFinal(viteConfig: any) {
    const { mergeConfig } = await import(pathToFileURL(PATHS.vite).href);
    const { default: tailwindcss } = await import(pathToFileURL(PATHS.tailwind).href);
    const merged = mergeConfig(viteConfig, {
      root: PATHS.storybookPackage,
      cacheDir: PATHS.cacheDir,
      plugins: [workspaceSources(), tailwindcss()],
      resolve: {
        dedupe: ["react", "react-dom"],
        alias: PATHS.cssPackages.map((name: string) => ({
          find: new RegExp("^" + name.replace(/[/@-]/g, "\\\\$&") + "(?=/|$)"),
          replacement: "$&",
          // Vite resolves an alias apart from the other plugins, so this one reads the package itself.
          customResolver(source: string, importer: string | undefined) {
            return importer?.startsWith(packagesRoot) ? stylesheetOf(source, importer) : null;
          },
        })),
      },
      optimizeDeps: {
        ...viteConfig.optimizeDeps,
        // Every web package's sources are scanned up front, so their npm imports are pre-bundled before
        // the page loads instead of found mid-run, each find reloading the page.
        entries: [
          ...[viteConfig.optimizeDeps?.entries ?? []].flat(),
          ...PATHS.scannedPackages.flatMap((dir: string) => [
            path.join(PATHS.workspace, "packages", dir, "src/**/*.{ts,tsx}"),
            // bun tests import what only the tests are given (and \`bun:test\`); one aborts the scan.
            "!" + path.join(PATHS.workspace, "packages", dir, "src/**/*.test.{ts,tsx}"),
          ]),
        ],
        include: [...(viteConfig.optimizeDeps?.include ?? []), ...prebundledDeps(PATHS.storybookPackage).include],
      },
    });
    merged.server = {
      ...merged.server,
      allowedHosts: true,
      fs: { allow: [PATHS.workspace, PATHS.runfiles, PATHS.outputBase] },
    };
    return merged;
  },
};

export default config;
`,
);
// The workspace's own preview, so a change to it reloads like a story does.
writeFileSync(
  join(configDir, "preview.tsx"),
  `// Written by packages/tddy-storybook/dev/driver.mjs on every start.
export { default } from ${JSON.stringify(join(workspace, "packages", "tddy-storybook", ".storybook", "preview.tsx"))};
`,
);

const args = process.argv.slice(2);
const has = (flag) => args.some((arg) => arg === flag || arg.startsWith(`${flag}=`));
const defaults = [
  ...(has("-p") || has("--port") ? [] : ["-p", "6006"]),
  ...(has("--host") ? [] : ["--host", "127.0.0.1"]),
  ...(has("--no-open") || has("--open") ? [] : ["--no-open"]),
];

// js_binary's launcher variables are for this process, not for Storybook's.
const env = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => !name.startsWith("JS_BINARY__") && name !== "NODE_OPTIONS"),
);
// The Node the launcher runs this program on; `process.execPath` is its wrapper, which needs the
// launcher's variables.
const node = process.env.JS_BINARY__NODE_BINARY;
if (!node) fail("JS_BINARY__NODE_BINARY is unset; this program runs as the js_binary //packages/tddy-storybook:dev");
const child = spawn(
  node,
  [cliOf("storybook"), "dev", "--config-dir", configDir, "--disable-telemetry", ...defaults, ...args],
  {
    cwd: scratch,
    stdio: "inherit",
    env: {
      ...env,
      STORYBOOK_DISABLE_TELEMETRY: "1",
      // Storybook names a package manager on start and fails when none of npm, pnpm and yarn is on
      // PATH, as outside the dev shell. Bazel resolves the packages from pnpm-lock.yaml; nothing here
      // installs, so the name is all it reads.
      npm_config_user_agent: "pnpm",
      // Storybook loads the framework's presets by name from its own place in the store; they are
      // tddy-storybook's dependencies (as in bundle/driver.mjs).
      NODE_PATH: join(storybookPackage, "node_modules"),
    },
  },
);
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(signal, () => child.kill(signal));
}
child.on("exit", (code, signal) => process.exit(signal ? 128 : (code ?? 1)));
