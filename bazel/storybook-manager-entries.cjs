// Preloaded into the Storybook build by bazel/storybook-bundle-driver.mjs.
//
// Storybook's manager builder writes one wrapper module per manager entry, and the wrapper imports
// the entry by its absolute path: a path of the action's sandbox, different in every build. Its
// minifier picks names by how often each character occurs in the sources, the wrappers among them,
// so the manager bundle differs between two builds of the same sources. This writes the import as a
// path relative to the wrapper, which is the same in every sandbox and compilation mode.

const fs = require("node:fs/promises");
const { syncBuiltinESMExports } = require("node:module");
const { dirname, isAbsolute, relative } = require("node:path");

const WRAPPER = /^import '(.+)';$/;
let rewritten = 0;

const writeFile = fs.writeFile;
fs.writeFile = function (file, data, ...rest) {
  const target = String(file).endsWith("-bundle.js") && typeof data === "string" ? WRAPPER.exec(data)?.[1] : undefined;
  if (target === undefined || !isAbsolute(target)) return writeFile.call(this, file, data, ...rest);
  rewritten += 1;
  return writeFile.call(this, file, `import '${relative(dirname(String(file)), target)}';`, ...rest);
};
syncBuiltinESMExports();

process.on("exit", (code) => {
  if (code === 0 && rewritten === 0) {
    process.stderr.write(
      "storybook-manager-entries: Storybook wrote no manager entry wrapper with an absolute import; " +
        "the manager bundle may differ between builds\n",
    );
    process.exitCode = 1;
  }
});
