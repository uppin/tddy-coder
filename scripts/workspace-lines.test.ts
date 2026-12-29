import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Change } from "./bazel-affected";
import { type Files, workspaceLines } from "./workspace-lines";

/**
 * A change of `Cargo.lock`, the root `Cargo.toml`, the root `BUILD.bazel` or a crate's `Cargo.toml` selects every target
 * unless it only says something about crates of this workspace. The comparison is pure: texts before and after go in.
 */

type Member = {
  dependencies?: string[];
  dev?: string[];
  build?: string[];
  /** `[target.'<cfg>'.dependencies]` */
  target?: Record<string, string[]>;
  features?: string[];
};
type Third = { name: string; version: string; dependencies?: string[] };
type Workspace = {
  members: Record<string, Member>;
  third: Third[];
  workspaceDependencies?: string[];
  profile?: string;
  buildRule?: string;
};

const nameOf = (dir: string) => `tddy-${dir.replace(/^packages\//, "").replaceAll("/", "-")}`.replace("tddy-tddy-", "tddy-");

const table = (title: string, lines: string[] | undefined) => (lines ? `[${title}]\n${lines.join("\n")}\n` : "");

const manifest = (dir: string, m: Member) =>
  [
    `[package]\nname = "${nameOf(dir)}"\nversion = "0.1.0"\n`,
    table("dependencies", m.dependencies),
    table("dev-dependencies", m.dev),
    table("build-dependencies", m.build),
    ...Object.entries(m.target ?? {}).map(([cfg, lines]) => table(`target.'${cfg}'.dependencies`, lines)),
    table("features", m.features),
  ].join("");

/** The files of a workspace as this repository has them. Every line of a member's lock block follows from its manifest. */
function files(w: Workspace): Record<string, string> {
  const dirs = Object.keys(w.members);
  const block = (name: string, version: string, source: boolean, deps: string[]) =>
    `[[package]]\nname = "${name}"\nversion = "${version}"\n${source ? 'source = "registry+x"\nchecksum = "c"\n' : ""}dependencies = ${JSON.stringify(deps)}\n\n`;
  const lockDependencies = (m: Member) =>
    [...(m.dependencies ?? []), ...(m.dev ?? []), ...(m.build ?? []), ...Object.values(m.target ?? {}).flat()].map((line) => line.split(/[ =]/)[0]).sort();
  const onBazel = dirs.map((dir) => `    "${dir.slice("packages/".length)}",\n`).join("");
  return {
    "Cargo.toml":
      `[workspace]\nresolver = "2"\nmembers = [\n${dirs.map((d) => `    "${d}",\n`).join("")}]\n` +
      table("workspace.dependencies", w.workspaceDependencies) +
      `[profile.dev]\ndebug = "${w.profile ?? "line-tables-only"}"\n`,
    "Cargo.lock":
      "# generated\nversion = 4\n\n" +
      w.third.map((t) => block(t.name, t.version, true, t.dependencies ?? [])).join("") +
      dirs.map((d) => block(nameOf(d), "0.1.0", false, lockDependencies(w.members[d]))).join(""),
    "BUILD.bazel": [
      'exports_files(["Cargo.lock"])',
      `_ON_BAZEL = [\n${onBazel}]`,
      "filegroup(",
      '    name = "workspace-cargo-files",',
      "    srcs = [",
      '        "Cargo.lock",',
      ...dirs.map((d) => `        "//${d}:${nameOf(d)}-cargo-files",`),
      '    ] + ["//packages/%s:%s-cargo-files" % (name, name) for name in _ON_BAZEL],',
      `    visibility = ["${w.buildRule ?? "//visibility:public"}"],`,
      ")",
      'FLAT_DEPENDENCY_PACKAGES = _ON_BAZEL + [\n    "tddy-a/api",\n]',
      "",
    ].join("\n"),
    ...Object.fromEntries(dirs.map((d) => [`${d}/Cargo.toml`, manifest(d, w.members[d])])),
  };
}

const SERDE: Third = { name: "serde", version: "1.0.1" };
const TOKIO: Third = { name: "tokio", version: "1.2.0" };
const BASE: Workspace = {
  members: {
    "packages/tddy-a": { dependencies: ['serde = { version = "1", features = ["derive"] }', 'tokio = "1"'] },
    "packages/tddy-b": { dependencies: ['tddy-a = { path = "../tddy-a" }'], dev: ['tokio = { version = "1", features = ["macros"] }'] },
  },
  third: [SERDE, TOKIO],
};

const withMember = (dir: string, member: Member, over: Workspace = BASE): Workspace => ({ ...over, members: { ...over.members, [dir]: member } });
const withoutMember = (dir: string): Workspace => ({ ...BASE, members: Object.fromEntries(Object.entries(BASE.members).filter(([d]) => d !== dir)) });

const reader = (contents: Record<string, string>): Files => (path) => contents[path];

/** The verdict on the step from `before` to `after`, with the files that differ as the changes. */
function verdictOf(before: Record<string, string>, after: Record<string, string>) {
  const paths = [...new Set([...Object.keys(before), ...Object.keys(after)])].filter((path) => before[path] !== after[path]);
  const changes: Change[] = paths.map((path) => ({ status: !(path in before) ? "A" : !(path in after) ? "D" : "M", path }));
  return workspaceLines(changes, reader(before), reader(after));
}
const step = (after: Workspace, before: Workspace = BASE) => verdictOf(files(before), files(after));
const narrow = { narrow: true as const };
const everything = (...named: string[]) => ({ narrow: false as const, reason: expect.stringMatching(new RegExp(named.map((n) => n.replace(/[.[\]()*+?^$|\\]/g, "\\$&")).join(".*"))) });

describe("a change that only says something about crates of this workspace is narrow", () => {
  test("a new crate that asks third-party crates for what others already ask", () => {
    const added = withMember("packages/tddy-c", { dependencies: ['serde = { version = "1", features = ["derive"] }', 'tddy-a = { path = "../tddy-a" }'] });

    expect(step(added)).toEqual(narrow);
  });

  test("a crate that is removed, whose third-party requests others still make", () => {
    expect(step(withoutMember("packages/tddy-b"), withMember("packages/tddy-b", { dependencies: ['tokio = "1"'] }))).toEqual(narrow);
  });

  test("a crate that moves to another directory", () => {
    const moved = { ...withoutMember("packages/tddy-b"), members: { "packages/tddy-a": BASE.members["packages/tddy-a"], "packages/tddy-a/b": { ...BASE.members["packages/tddy-b"], dependencies: ['tddy-a = { path = ".." }'] } } };

    expect(step(moved)).toEqual(narrow);
  });

  test("an exclude entry of the workspace", () => {
    const before = files(BASE);
    const after = { ...before, "Cargo.toml": before["Cargo.toml"].replace('resolver = "2"', 'resolver = "2"\nexclude = ["packages/x"]') };

    expect(verdictOf(before, after)).toEqual(narrow);
  });

  test("a feature that moves from a crate's tests to its program", () => {
    const moved = withMember("packages/tddy-b", { dependencies: ['tddy-a = { path = "../tddy-a" }', 'tokio = { version = "1", features = ["macros"] }'] });

    expect(step(moved)).toEqual(narrow);
  });

  test("a dependency renamed with `package =` onto the request others make", () => {
    const renamed = withMember("packages/tddy-c", { dependencies: ['json = { package = "serde", version = "1", features = ["derive"] }'] });

    expect(step(renamed)).toEqual(narrow);
  });

  test("a target-specific request that another crate already makes for the same target", () => {
    const unix = { "cfg(unix)": ['tokio = "1"'] };
    const before = withMember("packages/tddy-a", { ...BASE.members["packages/tddy-a"], target: unix });

    expect(step(withMember("packages/tddy-c", { target: unix }, before), before)).toEqual(narrow);
  });

  test("no file that says anything about third-party crates", () => {
    expect(workspaceLines([{ status: "M", path: "packages/tddy-a/src/lib.rs" }], () => undefined, () => undefined)).toEqual(narrow);
  });

  test("a Cargo.toml that is no member's", () => {
    const changes: Change[] = [{ status: "M", path: "packages/tddy-a/examples/workspace/Cargo.toml" }];

    expect(workspaceLines(changes, reader(files(BASE)), reader(files(BASE)))).toEqual(narrow);
  });
});

describe("a change of what the workspace asks of third-party crates selects everything", () => {
  test("a third-party crate at another version", () => {
    expect(step({ ...BASE, third: [{ ...SERDE, version: "1.0.2" }, TOKIO] })).toEqual(everything("Cargo.lock", "serde"));
  });

  test("a new third-party crate", () => {
    expect(step({ ...BASE, third: [SERDE, TOKIO, { name: "libc", version: "0.2.0" }] })).toEqual(everything("Cargo.lock", "libc"));
  });

  test("a new feature of a known third-party crate, asked by a new crate", () => {
    const added = withMember("packages/tddy-c", { dependencies: ['tokio = { version = "1", features = ["net"] }'] });

    expect(step(added)).toEqual(everything("tokio", "packages/tddy-c/Cargo.toml"));
  });

  test("a feature no crate asks for any more", () => {
    const dropped = withMember("packages/tddy-b", { dependencies: ['tddy-a = { path = "../tddy-a" }'], dev: ['tokio = "1"'] });

    expect(step(dropped)).toEqual(everything("tokio", "packages/tddy-b/Cargo.toml"));
  });

  test("the only request of a third-party crate that goes with its crate", () => {
    const only = withMember("packages/tddy-c", { dependencies: ['anyhow = "1"'] });

    expect(step(BASE, only)).toEqual(everything("anyhow", "packages/tddy-c/Cargo.toml"));
  });

  test("another version requirement of a known crate", () => {
    const other = withMember("packages/tddy-c", { dependencies: ['tokio = "1.2"'] });

    expect(step(other)).toEqual(everything("tokio", "packages/tddy-c/Cargo.toml"));
  });

  test("default features that are switched on for the first time", () => {
    const off = withMember("packages/tddy-a", { dependencies: ['serde = { version = "1", features = ["derive"] }', 'tokio = { version = "1", default-features = false }'] });
    const before = withMember("packages/tddy-b", { dependencies: ['tddy-a = { path = "../tddy-a" }'], dev: ['tokio = { version = "1", default-features = false, features = ["macros"] }'] }, off);
    const after = withMember("packages/tddy-c", { dependencies: ['tokio = "1"'] }, before);

    expect(step(after, before)).toEqual(everything("tokio", "packages/tddy-c/Cargo.toml"));
  });

  test("a request that is new for build scripts", () => {
    const build = withMember("packages/tddy-c", { build: ['tokio = "1"'] });

    expect(step(build)).toEqual(everything("tokio", "packages/tddy-c/Cargo.toml"));
  });

  test("a target-specific request", () => {
    const unix = withMember("packages/tddy-c", { target: { "cfg(unix)": ['tokio = { version = "1", features = ["net"] }'] } });

    expect(step(unix)).toEqual(everything("tokio", "packages/tddy-c/Cargo.toml"));
  });

  test("a new feature asked by a crate's own Cargo.toml, with the lockfile untouched", () => {
    const before = files(BASE);
    const after = { ...before, "packages/tddy-a/Cargo.toml": before["packages/tddy-a/Cargo.toml"].replace('tokio = "1"', 'tokio = { version = "1", features = ["net"] }') };

    expect(verdictOf(before, after)).toEqual(everything("tokio", "packages/tddy-a/Cargo.toml"));
  });

  test("an optional dependency that another crate now switches on through this crate's feature", () => {
    const optional: Member = { dependencies: ['serde = { version = "1", features = ["derive"] }', 'tokio = "1"', 'libc = { version = "0.2", optional = true }'], features: ['unix = ["dep:libc"]'] };
    const before = withMember("packages/tddy-a", optional);
    const after = withMember("packages/tddy-b", { ...BASE.members["packages/tddy-b"], dependencies: ['tddy-a = { path = "../tddy-a", features = ["unix"] }'] }, before);

    expect(step(after, before)).toEqual(everything("libc"));
  });

  test("a third-party feature that a new feature of our crate asks for, once it is switched on", () => {
    const before = withMember("packages/tddy-a", { ...BASE.members["packages/tddy-a"], features: ['net = ["tokio/net"]'] });
    const after = withMember("packages/tddy-c", { dependencies: ['tddy-a = { path = "../tddy-a", features = ["net"] }'] }, before);

    expect(step(after, before)).toEqual(everything("tokio", "net"));
  });

  test("a feature of our crate that nothing switches on changes nothing", () => {
    const unused = withMember("packages/tddy-a", { ...BASE.members["packages/tddy-a"], features: ['net = ["tokio/net"]'] });

    expect(step(unused)).toEqual(narrow);
  });

  test("features of our crate that are asked for one target only", () => {
    const before = withMember("packages/tddy-a", { ...BASE.members["packages/tddy-a"], features: ["extra = []"] });
    const after = withMember("packages/tddy-c", { target: { "cfg(unix)": ['tddy-a = { path = "../tddy-a", features = ["extra"] }'] } }, before);

    expect(step(after, before)).toEqual(everything("cfg(unix)", "tddy-a"));
  });

  test("a third-party dependency of an unchanged crate that changes in the lockfile", () => {
    const before = files(BASE);
    const after = { ...before, "Cargo.lock": before["Cargo.lock"].replace('dependencies = ["serde","tokio"]', 'dependencies = ["serde 1.0.1","tokio"]') };

    expect(verdictOf(before, after)).toEqual(everything("Cargo.lock", "tddy-a", "serde"));
  });
});

describe("any other change of the root files selects everything", () => {
  test.each([
    ["a profile", { profile: "full" }],
    ["the workspace dependencies", { workspaceDependencies: ['rstest = "1"'] }],
  ])("%s of the root Cargo.toml", (_, over) => {
    expect(step({ ...BASE, ...over })).toEqual(everything("Cargo.toml"));
  });

  test("a rule of the root BUILD.bazel", () => {
    expect(step({ ...BASE, buildRule: "//visibility:private" })).toEqual(everything("BUILD.bazel", "visibility"));
  });

  test("a line of the root BUILD.bazel that is no entry of a list of our crates", () => {
    const before = files(BASE);
    const after = { ...before, "BUILD.bazel": before["BUILD.bazel"].replace('        "Cargo.lock",\n', '        "Cargo.lock",\n        "install",\n') };

    expect(verdictOf(before, after)).toEqual(everything("BUILD.bazel", "install"));
  });

  test.each(["Cargo.lock", "Cargo.toml", "BUILD.bazel", "packages/tddy-a/Cargo.toml"])("%s that is missing before or after", (path) => {
    const whole = files(BASE);
    const { [path]: _, ...rest } = whole;
    const changes: Change[] = [{ status: "M", path: "Cargo.lock" }];

    expect(workspaceLines(changes, reader(rest), reader(whole))).toEqual(everything(path));
    expect(workspaceLines(changes, reader(whole), reader(rest))).toEqual(everything(path));
  });

  test.each([
    ["Cargo.lock", "[[package]"],
    ["Cargo.toml", "[workspace"],
    ["packages/tddy-a/Cargo.toml", "[dependencies"],
  ])("%s that does not parse", (path, text) => {
    const before = files(BASE);

    expect(verdictOf(before, { ...before, [path]: text })).toEqual(everything(path));
  });

  test.each([
    ["a dependency key the comparison does not know", 'tokio = { version = "1", artifact = "bin" }'],
    ["a path to a crate that is no member", 'other = { path = "../other" }'],
    ["an inherited dependency the workspace does not declare", "tokio = { workspace = true }"],
  ])("%s", (_, line) => {
    expect(step(withMember("packages/tddy-c", { dependencies: [line] }))).toEqual(everything("packages/tddy-c/Cargo.toml"));
  });

  test("a crate in the lockfile without a source that is no member", () => {
    const before = files(BASE);
    const after = { ...before, "Cargo.lock": `${before["Cargo.lock"]}[[package]]\nname = "vendored"\nversion = "1.0.0"\n` };

    expect(verdictOf(before, after)).toEqual(everything("Cargo.lock", "vendored"));
  });
});

test("this repository's own files are understood: each compared with itself, with every member read", () => {
  const root = join(import.meta.dir, "..");
  const here: Files = (path) => {
    try {
      return readFileSync(join(root, path), "utf8");
    } catch {
      return undefined;
    }
  };

  expect(workspaceLines([{ status: "M", path: "Cargo.lock" }], here, here)).toEqual(narrow);
});
