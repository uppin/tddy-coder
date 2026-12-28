import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Tests that run `cargo metadata` get the workspace from `//:workspace-cargo-files`, whose crates are written by hand
 * in the root BUILD.bazel: a glob does not see into other Bazel packages. A crate missing there fails those tests, and
 * only them, long after the change that forgot it.
 */

const ROOT = join(import.meta.dir, "..");

const quoted = (text: string) => [...text.matchAll(/^[^#]*?"([^"]+)"/gm)].map(([, value]) => value);

const between = (text: string, start: string, end: string) => {
  const from = text.indexOf(start);
  if (from < 0) throw new Error(`the root BUILD.bazel has no ${start.trim()}`);
  return text.slice(from + start.length, text.indexOf(end, from + start.length));
};

/** The directories of the crates `//:workspace-cargo-files` holds. */
function listedCrates(build: string): string[] {
  const named = ["_ON_BAZEL", "_OFF_BAZEL"].flatMap((list) => quoted(between(build, `\n${list} = [`, "]")));
  const labels = quoted(between(build, 'name = "workspace-cargo-files",', "] +")).filter((label) => label.startsWith("//"));
  return [...named.map((name) => `packages/${name}`), ...labels.map((label) => label.slice(2).split(":")[0])];
}

/** What to change in the root BUILD.bazel so that the filegroup holds the workspace's crates and no others. */
function problems(cargo: string, build: string): string[] {
  const { members } = (Bun.TOML.parse(cargo) as { workspace: { members: string[] } }).workspace;
  const listed = listedCrates(build);
  return [
    ...members
      .filter((crate) => !listed.includes(crate))
      .map((crate) => {
        const nested = crate.split("/").length > 2;
        const name = crate.slice("packages/".length);
        return nested
          ? `${crate} is missing: add "//${crate}:<crate name>-cargo-files" to workspace-cargo-files`
          : `${crate} is missing: add "${name}" to _ON_BAZEL`;
      }),
    ...listed.filter((crate) => !members.includes(crate)).map((crate) => `${crate} is listed but is no workspace member: remove it`),
  ];
}

describe("//:workspace-cargo-files", () => {
  test("holds every crate of the workspace and no other", () => {
    const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

    expect(problems(read("Cargo.toml"), read("BUILD.bazel"))).toEqual([]);
  });
});

describe("the comparison", () => {
  const aWorkspaceOf = (...crates: string[]) => `[workspace]\nmembers = [\n${crates.map((crate) => `    "${crate}",\n`).join("")}]\n`;

  const aBuildFile = ({ named = ["tddy-one"], nested = ["packages/tddy-one/contract"] } = {}) =>
    `
_ON_BAZEL = [
${named.map((name) => `    "${name}",\n`).join("")}]

_OFF_BAZEL = []

filegroup(
    name = "workspace-cargo-files",
    srcs = [
        "Cargo.toml",
        # Named unlike its path: "//packages/tddy-commented:out-cargo-files".
${nested.map((crate) => `        "//${crate}:some-name-cargo-files",\n`).join("")}    ] + ["//packages/%s:%s-cargo-files" % (name, name) for name in _ON_BAZEL],
)
`;

  test("a workspace that is listed whole has no problem", () => {
    expect(problems(aWorkspaceOf("packages/tddy-one", "packages/tddy-one/contract"), aBuildFile())).toEqual([]);
  });

  test("a nested crate that is not listed is named, with the line to add", () => {
    const cargo = aWorkspaceOf("packages/tddy-one", "packages/tddy-one/contract", "packages/tddy-one/testing");

    expect(problems(cargo, aBuildFile())).toEqual([
      'packages/tddy-one/testing is missing: add "//packages/tddy-one/testing:<crate name>-cargo-files" to workspace-cargo-files',
    ]);
  });

  test("a top-level crate that is not listed is named, with the line to add", () => {
    const cargo = aWorkspaceOf("packages/tddy-one", "packages/tddy-one/contract", "packages/tddy-two");

    expect(problems(cargo, aBuildFile())).toEqual(['packages/tddy-two is missing: add "tddy-two" to _ON_BAZEL']);
  });

  test("an entry whose crate is gone is named", () => {
    expect(problems(aWorkspaceOf("packages/tddy-one"), aBuildFile())).toEqual([
      "packages/tddy-one/contract is listed but is no workspace member: remove it",
    ]);
  });
});
