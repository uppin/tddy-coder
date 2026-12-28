// The driver of `tddy_web_bundle` (bazel/web.bzl): runs Vite once over the declared inputs and
// writes the bundle to the declared output directory, under the Node that rules_js brings.
//
//   web-bundle-driver --manifest <inputs file>
//
// The path is relative to the exec root, which the js_binary launcher hands over as
// JS_BINARY__EXECROOT. The manifest holds one declared source file per line: its path in the
// repository, a tab, and its path under the exec root. Vite is imported from the package's own node_modules and configured by the package's own vite.config.ts,
// which the dev servers and Cypress use unchanged. The one thing the driver serves itself is the
// build id (src/buildId.ts): the first 12 hex digits of a SHA-256 over the declared source files, in
// sorted order, by path in the repository and content. The path under the exec root names the platform
// and the compilation mode, which are no part of the bundle. The same sources give the same bundle, so two builds share
// their results; nothing in the bundle holds a time, a random value or a path of the build host.

import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, readFileSync, readdirSync, readlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

function parseArgs(argv) {
  const values = new Map();
  for (let i = 0; i < argv.length; i += 2) {
    if (!argv[i].startsWith("--") || argv[i + 1] === undefined) {
      throw new Error(`web-bundle-driver: unexpected argument '${argv[i]}'`);
    }
    values.set(argv[i].slice(2), argv[i + 1]);
  }
  if (!values.has("manifest")) throw new Error("web-bundle-driver: --manifest is required");
  return values;
}

/** The exec root the action runs in, from the js_binary launcher (aspect_rules_js). */
function execRoot() {
  const root = process.env.JS_BINARY__EXECROOT;
  if (!root) throw new Error("web-bundle-driver: JS_BINARY__EXECROOT is not set");
  return root;
}

/** The build id over the files the manifest names, in the order it holds (sorted by path). */
function buildIdOf(manifest, workspace) {
  const hash = createHash("sha256");
  for (const line of readFileSync(manifest, "utf8").split("\n")) {
    if (line === "") continue;
    const [name, path] = line.split("\t");
    hash.update(name);
    hash.update("\0");
    hash.update(readFileSync(resolve(workspace, path)));
  }
  return hash.digest("hex").slice(0, 12);
}

/** The ESM entry of the `vite` package the given directory resolves, as a file URL. */
async function importVite(packageDir) {
  const req = createRequire(join(packageDir, "package.json"));
  const manifestPath = req.resolve("vite/package.json");
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  const entry = manifest.exports?.["."]?.import ?? manifest.main;
  if (typeof entry !== "string") {
    throw new Error("web-bundle-driver: vite's package.json names no ESM entry");
  }
  return import(pathToFileURL(resolve(dirname(manifestPath), entry)).href);
}

/**
 * The packages every web package's node_modules resolves to the same place, by where their links
 * point, and that the bundling package itself can resolve. A package that two web packages both
 * link resolves once: their links are read where they sit, and a name with one target among them is
 * deduped to it. A name with two targets stays alone — the two packages want two versions of it,
 * and forcing one would silently drop the other. A name the bundling package cannot resolve stays
 * alone too: the dedupe would resolve it from a place that has none.
 */
function dedupablePackages(packagesDir, bundlingPackage) {
  const bundling = join(bundlingPackage, "node_modules");
  const targets = new Map();
  for (const pkg of readdirSync(packagesDir)) {
    const nm = join(packagesDir, pkg, "node_modules");
    if (!existsSync(nm)) continue;
    for (const entry of readdirSync(nm)) {
      const names = entry.startsWith("@") ? readdirSync(join(nm, entry)).map((sub) => `${entry}/${sub}`) : [entry];
      for (const name of names) {
        if (!existsSync(join(bundling, name))) continue;
        const link = join(nm, entry, ...name.split("/").slice(1));
        if (!lstatSync(link).isSymbolicLink()) continue;
        const target = resolve(dirname(link), readlinkSync(link));
        if (!targets.has(name)) targets.set(name, new Set());
        targets.get(name).add(target);
      }
    }
  }
  return [...targets].filter(([, set]) => set.size === 1).map(([name]) => name);
}

const args = parseArgs(process.argv.slice(2));
const workspace = execRoot();

// The tree Vite works in is the package's build directory under the output tree, where the copies
// of the sources, the entry document and the node_modules links are. The manifest the action writes
// sits beside it, in the same directory. The working directory moves there too: tools that resolve
// a dependency by name (the React compiler's babel plugin, for one) start at the process's working
// directory, where the package's node_modules is. The scanner of Tailwind walks this directory and
// nothing else, so the stylesheet is made of exactly the sources the action declares.
const root = dirname(resolve(workspace, args.get("manifest")));
const manifest = resolve(workspace, args.get("manifest"));
process.chdir(root);
const buildId = buildIdOf(manifest, workspace);
const buildIdModule = resolve(root, "src/buildId.ts");

// Vite resolves the config file to its real place in the output tree — the staged tree links to it,
// as it links to every input. The aliases in the config are relative to the config's own directory
// (`../tddy-livekit-rpc-web/src/index.ts`, for one), so a config outside this tree resolves the
// sources it names outside it too, and everything they reach is bundled a second time, beside the
// copy the node_modules links already bring in. A copy of the config inside this tree keeps the
// aliases — and with them the whole graph — in it.
const configFile = join(root, "vite.config.bazel.ts");
copyFileSync(join(root, "vite.config.ts"), configFile);

// Serves src/buildId.ts itself: the module content is the build id, not what the checkout holds
// (which a `bun run build` rewrites with a timestamp). No other module is touched.
const buildIdPlugin = {
  name: "tddy:bazel-build-id",
  enforce: "pre",
  load(id) {
    if (id.split("\\").join("/") === buildIdModule.split("\\").join("/")) {
      return `// Served by the Bazel build (bazel/web-bundle-driver.mjs)\nexport const BUILD_ID = ${JSON.stringify(buildId)};\n`;
    }
    return null;
  },
};

const { build } = await importVite(root);
await build({
  root,
  configFile,
  resolve: {
    dedupe: dedupablePackages(join(root, ".."), root),
  },
  build: {
    outDir: join(root, "dist"),
  },
  plugins: [buildIdPlugin],
});
