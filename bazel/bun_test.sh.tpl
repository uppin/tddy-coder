#!/bin/bash
# The runner of a web package's `:unit` target (bazel/web.bzl): the package's tests, with the pinned
# bun, the package's own bunfig.toml if it has one, and the preload of the root bunfig (scripts/test-each.ts) added
# to it, since bun reads one config and the root one is not this package's. The JUnit XML goes to
# XML_OUTPUT_FILE.
set -euo pipefail

# The tests run from the package's directory in the runfiles tree, where its bunfig and its
# node_modules sit, so its imports resolve the way they do in the checkout. The tree's root is the
# working directory the test starts in.
root="$PWD"
cd "{PACKAGE}"

# What the test finds by name (tddy_web_package `unit_paths`).
{PATHS}

# The bun Bazel downloaded (a path relative to this tree's root, from the rule).
bun="$root/{BUN}"

# One bunfig.toml of its own: the package's, with the root bunfig's preload of scripts/test-each.ts
# added. The added path is absolute in this tree, since the package's directory is not the root. bun
# reads TOML but writes none, so the merged [test] section is written here, and a setting this
# writer does not know fails the run rather than being left out.
merged="$TEST_TMPDIR/bunfig.toml"
TEST_EACH="$root/scripts/test-each.ts" \
PACKAGE_BUNFIG="bunfig.toml" \
MERGED_BUNFIG="$merged" \
  "$bun" -e '
const bunfig = Bun.file(process.env.PACKAGE_BUNFIG);
const settings = (await bunfig.exists()) ? Bun.TOML.parse(await bunfig.text()) : {};
const { test = {}, ...others } = settings;
if (Object.keys(others).length > 0) throw new Error(`bun_test.sh.tpl: the merged bunfig does not hold ${Object.keys(others)}`);
if (test.preload === undefined) test.preload = [];
test.preload.push(process.env.TEST_EACH);
const lines = ["[test]"];
for (const [key, value] of Object.entries(test)) {
  if (typeof value === "string") lines.push(`${key} = ${JSON.stringify(value)}`);
  else if (Array.isArray(value)) lines.push(`${key} = [${value.map((entry) => JSON.stringify(entry)).join(", ")}]`);
  else if (typeof value === "boolean") lines.push(`${key} = ${value}`);
  else throw new Error(`bun_test.sh.tpl: the bunfig setting ${key} is a ${typeof value}, which the merged bunfig does not hold`);
}
await Bun.write(process.env.MERGED_BUNFIG, lines.join("\n") + "\n");
'

# One test file of the package that did not run is a failed run: a file bun did not match, or one
# whose import failed before its suite was reported, would otherwise pass as a green run of nothing.
# The JUnit report holds a suite per file that ran.
"$bun" --config="$merged" test {TEST_ROOTS} --reporter=junit --reporter-outfile="$XML_OUTPUT_FILE"

expected=({TEST_FILES})
for file in "${expected[@]}"; do
  if ! grep -qF "$file" "$XML_OUTPUT_FILE"; then
    echo "bun_test: $file did not run (the report does not name it)" >&2
    exit 1
  fi
done
