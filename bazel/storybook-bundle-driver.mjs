// The driver of `tddy_storybook_bundle` (bazel/web.bzl): runs Storybook's `build` once over the
// declared inputs and writes the static site to the declared output directory, under the Node that
// rules_js brings.
//
//   storybook-bundle-driver --root <package directory> --out <output directory>
//
// Both paths are relative to the exec root, which the js_binary launcher hands over as
// JS_BINARY__EXECROOT. The same sources give the same site: nothing in it holds a time or a path of
// the build host.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

function parseArgs(argv) {
  const values = new Map();
  for (let i = 0; i < argv.length; i += 2) {
    if (!argv[i].startsWith("--") || argv[i + 1] === undefined) {
      throw new Error(`storybook-bundle-driver: unexpected argument '${argv[i]}'`);
    }
    values.set(argv[i].slice(2), argv[i + 1]);
  }
  for (const name of ["root", "out"]) {
    if (!values.has(name)) throw new Error(`storybook-bundle-driver: --${name} is required`);
  }
  return values;
}

/** The exec root the action runs in, from the js_binary launcher (aspect_rules_js). */
function execRoot() {
  const root = process.env.JS_BINARY__EXECROOT;
  if (!root) throw new Error("storybook-bundle-driver: JS_BINARY__EXECROOT is not set");
  return root;
}

/** The command line of the `storybook` package the given directory resolves. */
function storybookCli(packageDir) {
  const manifestPath = createRequire(join(packageDir, "package.json")).resolve("storybook/package.json");
  const { bin } = JSON.parse(readFileSync(manifestPath, "utf8"));
  const entry = typeof bin === "string" ? bin : bin?.storybook;
  if (!entry) throw new Error("storybook-bundle-driver: storybook's package.json names no command");
  return resolve(dirname(manifestPath), entry);
}

const args = parseArgs(process.argv.slice(2));
const workspace = execRoot();
const root = resolve(workspace, args.get("root"));
const out = resolve(workspace, args.get("out"));

// What Storybook and the tools it starts write beside the output stays in a folder of this action.
const scratch = mkdtempSync(join(tmpdir(), "storybook-"));
const home = join(scratch, "home");
mkdirSync(home);

const managerEntries = fileURLToPath(new URL("./storybook-manager-entries.cjs", import.meta.url));
const built = spawnSync(
  process.execPath,
  ["--require", managerEntries, storybookCli(root), "build", "--config-dir", ".storybook", "--output-dir", out, "--disable-telemetry"],
  {
    cwd: root,
    stdio: "inherit",
    env: {
      ...process.env,
      HOME: home,
      XDG_CACHE_HOME: join(home, ".cache"),
      XDG_CONFIG_HOME: join(home, ".config"),
      TMPDIR: scratch,
      STORYBOOK_DISABLE_TELEMETRY: "1",
      // Storybook loads the framework and its presets by name from its own package's place in the
      // store, which does not depend on them. They are the bundling package's dependencies.
      NODE_PATH: join(root, "node_modules"),
    },
  },
);
rmSync(scratch, { recursive: true, force: true });
if (built.error) throw built.error;
if (built.status !== 0) process.exit(built.status ?? 1);

// Storybook's description of the run: the time it was made and, under `userSince`, the time its
// empty home folder was first used. The site does not read it, and it is the one file that differs
// between two builds of the same sources.
rmSync(join(out, "project.json"));
