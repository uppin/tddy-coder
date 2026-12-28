import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import {
  type Change,
  changedScope,
  fullRebuildReason,
  type Graph,
  parseCliArgs,
  parseNameStatus,
  parseQueryJsonl,
  type Rule,
  type Selection,
  selectTargets,
  toAcceptanceList,
} from "./bazel-affected";

/**
 * The `Bazel` PR check selects the targets a PR's changes reach, plus every target that depends on
 * them, and hands them to scripts/bazel-acceptance.sh. The selection is pure: these tests feed it a
 * change list and a graph, with no git, GitHub or Bazel.
 *
 * Plan: docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-pr-checks.md (#bazel-rust-3 11/12)
 */

const NONHERMETIC = ["external", "no-sandbox", "nonhermetic"];

const rule = (label: string, kind: string, inputs: string[], tags: string[] = []): Rule => ({ label, kind, tags, inputs });

/**
 * A small workspace shaped like this one: a library with unit and integration tests and a cargo-files
 * filegroup, an `:api` subpackage, a consumer with a binary, a crate with non-hermetic tests and a
 * manual target, and the root filegroup over every crate's cargo files.
 */
const GRAPH: Graph = {
  packages: ["", "bazel", "packages/core", "packages/core/api", "packages/app", "packages/vm"],
  rules: [
    rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs", "//packages/core:src/a.rs", "@crates//:serde"]),
    rule("//packages/core:core-unit", "rust_test", ["//packages/core:core", "//packages/core:src/lib.rs"]),
    rule("//packages/core:test-shape", "rust_test", ["//packages/core:tests/shape.rs", "//packages/core:core"]),
    rule("//packages/core:core-cargo-files", "filegroup", [
      "//packages/core:Cargo.toml",
      "//packages/core:src/lib.rs",
      "//packages/core:src/a.rs",
      "//packages/core:tests/shape.rs",
    ]),
    rule("//packages/core/api:api", "rust_library", ["//packages/core/api:src/lib.rs"]),
    rule("//packages/app:app", "rust_library", ["//packages/app:src/lib.rs", "//packages/core:core"]),
    rule("//packages/app:test-uses-core-files", "rust_test", [
      "//packages/app:tests/files.rs",
      "//packages/app:app",
      "//packages/core:core-cargo-files",
    ]),
    rule("//packages/app:bin-app", "rust_binary", ["//packages/app:src/main.rs", "//packages/app:app"]),
    rule("//packages/vm:vm", "rust_library", ["//packages/vm:src/lib.rs", "//packages/core/api:api"]),
    rule("//packages/vm:nonhermetic-test-boot", "rust_test", ["//packages/vm:tests/boot.rs", "//packages/vm:vm"], [...NONHERMETIC, "qemu"]),
    rule("//packages/vm:nonhermetic-vm-unit", "rust_test", ["//packages/vm:vm"], [...NONHERMETIC, "host-root"]),
    rule("//packages/vm:manual-thing", "genrule", ["//packages/vm:vm"], ["manual"]),
    rule("//:workspace-cargo-files", "filegroup", ["//packages/core:core-cargo-files"]),
  ],
};

const modified = (path: string): Change => ({ status: "M", path });
const deleted = (path: string): Change => ({ status: "D", path });

const select = (...changes: Change[]) => selectTargets(changes, GRAPH);

/** The directives of an acceptance list, comments and blank lines dropped. */
const directives = (list: string) =>
  list
    .split("\n")
    .map((line) => line.replace(/#.*/, "").trim())
    .filter((line) => line.length > 0);

describe("the changed Rust code", () => {
  /** Every target of a package holds all its files as data, as the `tddy_rust_crate` macro gives them. */
  const CORE_FILES = ["Cargo.toml", "build.rs", "src/lib.rs", "src/prompt.md", "tests/shape.rs", "tests/size.rs", "tests/support/mod.rs", "docs/core.md", "README.md"].map((file) => `//packages/core:${file}`);
  const core = (name: string, kind: string, sources: string[], tags: string[] = []): Rule => ({
    ...rule(`//packages/core:${name}`, kind, CORE_FILES, tags),
    sources: sources.map((file) => `//packages/core:${file}`),
  });
  const CHANGED: Graph = {
    packages: ["", "packages/core", "packages/app", "packages/testkit", "packages/wire", "packages/guard", "tools/lint-canary"],
    rules: [
      core("bin-core", "rust_binary", ["src/main.rs"]),
      rule("//packages/testkit:testkit", "rust_library", ["//packages/wire:wire", "@crates//:serde"]),
      rule("//packages/wire:wire", "rust_library", []),
      core("core", "rust_library", ["src/lib.rs"]),
      core("core-unit", "rust_test", []),
      { ...core("test-shape", "rust_test", ["tests/shape.rs", "tests/support/mod.rs"]), inputs: [...CORE_FILES, "//packages/core:core", "//packages/testkit:testkit"] },
      core("nonhermetic-test-size", "rust_test", ["tests/size.rs", "tests/support/mod.rs"], [...NONHERMETIC, "host-root"]),
      core("build-script_", "rust_binary", ["build.rs"], ["manual"]),
      rule("//packages/core:core-cargo-files", "filegroup", CORE_FILES),
      { ...rule("//packages/app:app", "rust_library", ["//packages/app:src/lib.rs", "//packages/core:core"]), sources: ["//packages/app:src/lib.rs"] },
      { ...rule("//packages/app:test-installer", "rust_test", ["//packages/app:tests/installer.rs", "//packages/app:app", "//:install", "//:root-files", "//packages/core:core-cargo-files"]), sources: ["//packages/app:tests/installer.rs"] },
      // It reads the crate's files and uses none of its code.
      { ...rule("//packages/guard:test-guard", "rust_test", ["//packages/guard:tests/guard.rs", "//packages/core:core-cargo-files"]), sources: ["//packages/guard:tests/guard.rs"] },
      rule("//:root-files", "filegroup", ["//:desktop.yaml.production"]),
      { ...rule("//tools/lint-canary:library", "rust_library", [], ["manual"]), sources: ["//tools/lint-canary:library.rs"] },
    ],
  };
  const scopeOf = (...changes: Change[]) => changedScope(changes, CHANGED);
  const inCore = (...names: string[]) => names.map((name) => `//packages/core:${name}`);
  const ALL_OF_CORE = {
    scope: "changed" as const,
    reason: "the change is in 1 package(s)",
    build: [...inCore("bin-core", "build-script_", "core", "core-unit", "nonhermetic-test-size", "test-shape"), "//packages/testkit:testkit", "//packages/wire:wire"],
    check: inCore("bin-core", "build-script_", "core", "core-unit", "nonhermetic-test-size", "test-shape"),
    tests: inCore("core-unit", "test-shape"),
    link: [],
  };
  /** What a change to the production code of `core` selects: the package, and what uses it. */
  const CORE_AND_DEPENDENTS = {
    scope: "changed" as const,
    reason: "the change is in 1 package(s), and 2 target(s) elsewhere depend on it",
    build: ["//packages/app:app", "//packages/app:test-installer", ...ALL_OF_CORE.build],
    check: ALL_OF_CORE.check,
    tests: ["//packages/app:test-installer", ...ALL_OF_CORE.tests],
    link: [],
  };

  test.each([
    modified("packages/core/src/lib.rs"),
    modified("packages/core/build.rs"),
    modified("packages/core/src/prompt.md"), // compiled in with `include_str!`, or read by a test
    modified("packages/core/BUILD.bazel"),
    modified("packages/core/Cargo.toml"),
    deleted("packages/core/src/old.rs"),
  ])("%o selects its whole package, tests included, and builds and tests what depends on it, without linting that", (change) => {
    expect(scopeOf(change)).toEqual(CORE_AND_DEPENDENTS);
  });

  test("a dependent of a dependent is selected too, and of its package nothing else", () => {
    // Given `wire`, which the testkit uses, which one test of `core` uses
    const { build, check, tests } = scopeOf(modified("packages/wire/BUILD.bazel"));

    // Then
    expect(tests).toEqual(inCore("test-shape"));
    expect(build).toEqual([...inCore("core", "test-shape"), "//packages/testkit:testkit", "//packages/wire:wire"]);
    expect(check).toEqual(["//packages/wire:wire"]);
  });

  test("a library that compiles in a file from outside its package has dependents too when that file changed", () => {
    // Given
    const compilesIn = CHANGED.rules.map((r) => (r.label === "//packages/testkit:testkit" ? { ...r, inputs: [...r.inputs, "//:install"] } : r));

    // When
    const { tests } = changedScope([modified("install")], { ...CHANGED, rules: compilesIn });

    // Then
    expect(tests).toEqual(["//packages/app:test-installer", ...inCore("test-shape")]);
  });

  test("a test that only reads the files of a changed crate does not depend on it", () => {
    expect(scopeOf(modified("packages/core/src/lib.rs")).tests).not.toContain("//packages/guard:test-guard");
  });

  test.each(["packages/core/docs/core.md", "packages/core/README.md", "packages/core/tests/fixture.json"])("%s is in no library, so nothing outside its package is selected", (path) => {
    // Given that every target of the package holds the file as data
    const holdsIt = CHANGED.rules.map((r) => (r.label.startsWith("//packages/core:") ? { ...r, inputs: [...r.inputs, `//packages/core:${path.slice("packages/core/".length)}`] } : r));

    // When
    const scope = changedScope([modified(path)], { ...CHANGED, rules: holdsIt });

    // Then
    expect(scope).toEqual(ALL_OF_CORE);
  });

  test("what is linted and every library that it or its tests use is prepared first", () => {
    // Given a test alone, which uses the library it tests and a testkit with a library of its own
    const { build, check } = scopeOf(modified("packages/core/tests/shape.rs"));

    // Then
    expect(check).toEqual(inCore("test-shape"));
    expect(build).toEqual([...inCore("core", "test-shape"), "//packages/testkit:testkit", "//packages/wire:wire"]);
  });

  test("a test that needs the host is linted, not run", () => {
    // When
    const { check, tests } = scopeOf(modified("packages/core/src/lib.rs"));

    // Then
    expect(check).toContain("//packages/core:nonhermetic-test-size");
    expect(tests).not.toContain("//packages/core:nonhermetic-test-size");
  });

  describe("and the e2e rigs", () => {
    /** The rig starts the program `cli`, which holds `app` and so `core`. */
    const RIG = "//packages/e2e/flow:test-flow";
    const rig = (name: string, tags: string[]): Rule => ({
      ...rule(`//packages/e2e/flow:${name}`, "rust_test", ["//packages/e2e/flow:tests/flow.rs", "//packages/cli:bin-cli"], ["e2e", ...tags]),
      sources: ["//packages/e2e/flow:tests/flow.rs"],
    });
    const WITH_RIG: Graph = {
      packages: [...CHANGED.packages, "packages/cli", "packages/e2e/flow"],
      rules: [
        ...CHANGED.rules,
        { ...rule("//packages/cli:bin-cli", "rust_binary", ["//packages/cli:src/main.rs", "//packages/app:app"]), sources: ["//packages/cli:src/main.rs"] },
        { ...core("proto-reader", "genrule", []), inputs: ["//packages/core:proto/wire.proto"] },
        { ...rule("//packages/app:api", "rust_library", ["//packages/core:proto-reader"]), sources: [] },
        { ...rule("//packages/cli:bin-wire", "rust_binary", ["//packages/app:api"]), sources: [] },
        rig("test-flow", []),
        rig("nonhermetic-test-room", [...NONHERMETIC, "livekit"]),
        { ...rig("test-wire", []), inputs: ["//packages/cli:bin-wire"], sources: [] },
      ],
    };
    const scopeOf = (...changes: Change[]) => changedScope(changes, WITH_RIG);

    test("a rig depends on the code of its program: it runs when that changed, with every library of the program prepared first", () => {
      // When
      const { scope, build, check, tests, link } = scopeOf(modified("packages/core/src/lib.rs"));

      // Then
      expect(scope).toBe("changed");
      expect(tests).toEqual([...CORE_AND_DEPENDENTS.tests, RIG]);
      expect(build).toContain("//packages/app:app");
      expect(check).toEqual(ALL_OF_CORE.check);
      expect(link).toEqual(["//packages/cli:bin-cli", "//packages/e2e/flow:nonhermetic-test-room"]);
    });

    test("a rig whose program has nothing of the change does not run", () => {
      expect(scopeOf(modified("packages/testkit/src/lib.rs")).tests).not.toContain(RIG);
    });

    test("a change of the wire protocol selects what is generated from it and what uses that, although it is no Rust code", () => {
      expect(scopeOf(modified("packages/core/proto/wire.proto"))).toMatchObject({
        scope: "changed",
        check: [],
        tests: ["//packages/e2e/flow:test-wire"],
        link: ["//packages/cli:bin-wire"],
      });
    });

    test.each(["packages/core/tests/shape.rs", "packages/core/docs/core.md", "packages/core/README.md"])("a change to %s, which is in no program, runs no rig", (path) => {
      expect(scopeOf(modified(path)).tests).not.toContain(RIG);
    });

    test("a text compiled into a program is part of it, although it is Markdown: its crate and the rig run", () => {
      expect(scopeOf(modified("packages/core/src/prompt.md"))).toMatchObject({ scope: "changed", check: ALL_OF_CORE.check, tests: [...CORE_AND_DEPENDENTS.tests, RIG] });
    });

    test.each([deleted("packages/core/src/gone.rs"), modified("packages/core/BUILD.bazel"), modified("packages/core/Cargo.toml")])("$status $path runs the rig of the program that holds the crate", (change) => {
      expect(scopeOf(change).tests).toContain(RIG);
    });

    test.each([deleted("packages/core/tests/gone.rs"), deleted("scripts/gone.ts")])("$status $path runs no rig", (change) => {
      expect(scopeOf(change).tests).not.toContain(RIG);
    });

    test("a change to everything runs and lints the rigs too", () => {
      // When
      const { scope, check, tests, link } = scopeOf(modified("MODULE.bazel"));

      // Then
      expect(scope).toBe("everything");
      expect(link).toEqual([]); // the lint compiles it all
      expect(tests).toContain(RIG);
      expect(check).toContain(RIG);
    });

    test("a changed suite of a rig runs, except where it needs the host", () => {
      expect(scopeOf(modified("packages/e2e/flow/tests/flow.rs"))).toMatchObject({
        check: ["//packages/e2e/flow:nonhermetic-test-room", RIG],
        tests: [RIG],
      });
    });
  });

  test("a changed test is selected alone, and a file tests share with each test that compiles it", () => {
    expect(scopeOf(modified("packages/core/tests/shape.rs")).check).toEqual(inCore("test-shape"));
    expect(scopeOf(modified("packages/core/tests/support/mod.rs")).check).toEqual(inCore("nonhermetic-test-size", "test-shape"));
  });

  test.each(["install", "desktop.yaml.production"])("%s, outside its package, selects the test that reads it, by name or in a group, alone", (path) => {
    expect(scopeOf(modified(path)).check).toEqual(["//packages/app:test-installer"]);
  });

  test("a change to files no Rust target reads selects nothing", () => {
    expect(scopeOf(modified("docs/dev/guides/ci.md"), modified("packages/web/README.md"), deleted("docs/old.md"))).toMatchObject({ scope: "none", build: [], check: [], tests: [] });
  });

  test.each(["MODULE.bazel", ".bazelrc", "bazel/rust.bzl", "Cargo.lock", "Cargo.toml", "scripts/bazel-lint.sh", "tools/lint-canary/canaries.txt"])(
    "a change to %s, which can change every target, selects everything but the canaries and names itself as the reason",
    (path) => {
      // When
      const { scope, reason, check, build } = scopeOf(modified(path));

      // Then
      expect({ scope, reason }).toEqual({ scope: "everything", reason: path });
      expect(check).toEqual(expect.arrayContaining(["//packages/app:app", ...ALL_OF_CORE.check]));
      expect(check).not.toContain("//tools/lint-canary:library");
      expect(build).toEqual(expect.arrayContaining(check));
    },
  );

  test.each(["bazel/web.bzl", "bazel/web_bundle.bzl", "bazel/web-bundle-driver.mjs"])("a change to %s, which only the web packages use, selects no Rust code", (path) => {
    expect(scopeOf(modified(path))).toMatchObject({ scope: "none", build: [], check: [], tests: [], link: [] });
  });

  test("a change to the web rules leaves the selection of the Rust code beside it as it is", () => {
    expect(scopeOf(modified("bazel/web.bzl"), modified("packages/core/src/lib.rs"))).toEqual(scopeOf(modified("packages/core/src/lib.rs")));
  });

  test("a change to WebRTC's files, whose names start with web too, selects everything", () => {
    expect(scopeOf(modified("bazel/webrtc-sys-out-dir.patch")).scope).toBe("everything");
  });

  test("everything is selected when everything is asked for", () => {
    expect(changedScope([], CHANGED, { all: true }).scope).toBe("everything");
  });
});

describe("the web rules", () => {
  const ROOT = join(import.meta.dir, "..");
  /** The Bazel files a package or another rule file could load the web rules from. */
  const bazelFiles = [
    "BUILD.bazel",
    "MODULE.bazel",
    ...["bazel", "packages", "scripts", "tools"].flatMap((dir) =>
      readdirSync(join(ROOT, dir), { withFileTypes: true }).flatMap((entry) => (entry.isDirectory() ? [`${dir}/${entry.name}/BUILD.bazel`] : entry.name.endsWith(".bzl") ? [`${dir}/${entry.name}`] : [])),
    ),
  ].filter((path) => existsSync(join(ROOT, path)));
  const loadsWebRules = (path: string) => /"(\/\/bazel)?:web([-_][^"]*)?\.bzl"/.test(readFileSync(join(ROOT, path), "utf8"));

  test("are loaded by web packages, and by nothing that holds Rust code", () => {
    // Given
    const loading = bazelFiles.filter(loadsWebRules);

    // Then — a change to them is left out of the Rust checks, so no Rust target may depend on them.
    expect(loading.length).toBeGreaterThan(0);
    expect(loading.filter((path) => !/^packages\/[^/]+\/BUILD\.bazel$/.test(path))).toEqual([]);
    expect(loading.filter((path) => readFileSync(join(ROOT, path), "utf8").includes("rust.bzl"))).toEqual([]);
  });
});

describe("full-rebuild triggers", () => {
  test.each([
    "MODULE.bazel",
    ".bazelversion",
    ".bazelrc",
    ".bazelignore",
    "REPO.bazel",
    "BUILD.bazel",
    "bazel/rust.bzl",
    "bazel/BUILD.bazel",
    "bazel/webrtc-sys-out-dir.patch",
    "packages/core/defs.bzl",
    "Cargo.lock",
    "Cargo.toml",
    "packages/core/Cargo.toml",
    "scripts/bazel-capabilities.sh",
    "scripts/bazel-affected.ts",
    "scripts/bazel-acceptance.sh",
    "scripts/bazel-run.sh",
    "scripts/bazel-shards.ts",
    "scripts/bazel-junit.ts",
    "scripts/bazel-release-check.sh",
    "scripts/bazel-coverage-check.ts",
    "tools/release-canary/BUILD.bazel",
    "tools/release-canary/debug_only_call.rs",
    "scripts/real-git.ts",
    ".github/workflows/bazel.yml",
    ".github/workflows/build-gate.yml",
  ])("%s forces a full rebuild", (path) => {
    // When
    const reason = fullRebuildReason(path);

    // Then
    expect(reason).not.toBeNull();
  });

  test.each([
    "packages/core/src/lib.rs",
    "packages/core/BUILD.bazel",
    "packages/core/api/BUILD.bazel",
    "bazel/acceptance/core.txt",
    "bazel/web.bzl",
    "bazel/web-bundle-driver.mjs",
    "docs/dev/guides/bazel.md",
    "packages/tddy-web/src/index.ts",
    "scripts/bazel-affected.test.ts",
    ".github/workflows/ci.yml",
  ])("%s does not force a full rebuild", (path) => {
    // When
    const reason = fullRebuildReason(path);

    // Then
    expect(reason).toBeNull();
  });

  test("one trigger among ordinary changes makes the whole run full, naming the trigger", () => {
    // When
    const selection = select(modified("packages/core/src/a.rs"), modified("MODULE.bazel"));

    // Then
    expect(selection.mode).toBe("full");
    expect(selection.reason).toContain("MODULE.bazel");
  });

  test("a full run selects every target, tests split from builds, manual targets left out", () => {
    // When
    const selection = select(modified("Cargo.lock"));

    // Then
    expect(selection.build).toEqual([
      "//:workspace-cargo-files",
      "//packages/app:app",
      "//packages/app:bin-app",
      "//packages/core/api:api",
      "//packages/core:core",
      "//packages/core:core-cargo-files",
      "//packages/vm:vm",
    ]);
    expect(selection.test).toEqual(["//packages/app:test-uses-core-files", "//packages/core:core-unit", "//packages/core:test-shape"]);
    expect(selection.nonhermetic).toEqual([
      { tag: "qemu", label: "//packages/vm:nonhermetic-test-boot" },
      { tag: "host-root", label: "//packages/vm:nonhermetic-vm-unit" },
    ]);
  });

  test("selecting all (a dispatch) is a full run with no change at all", () => {
    // When
    const selection = selectTargets([], GRAPH, { all: true });

    // Then
    expect(selection.mode).toBe("full");
    expect(selection.build).toContain("//packages/vm:vm");
  });
});

describe("the targets of the web packages", () => {
  const WEB = [
    rule("//packages/web:code", "js_library", ["//packages/web:src/index.ts"], ["web"]),
    rule("//:node_modules", "js_library", ["//:.aspect_rules_js/node_modules/react@19.0.0/ref"]),
    rule("//:.aspect_rules_js/node_modules/web@0.0.0/ref", "alias", ["//:.aspect_rules_js/node_modules/web@0.0.0"]),
    rule("//packages/web:node_modules/react", "npm_link_package_store", ["//:.aspect_rules_js/node_modules/react@19.0.0/ref"]),
  ];
  const graph: Graph = { packages: [...GRAPH.packages, "packages/web"], rules: [...GRAPH.rules, ...WEB] };

  test("are left to the web checks, the links of their npm packages included", () => {
    // Given a change that selects everything
    const changes = [modified("BUILD.bazel")];

    // Then the Rust checks do the same as without the web packages
    expect(changedScope(changes, graph)).toEqual(changedScope(changes, GRAPH));
    expect(selectTargets(changes, graph)).toEqual(selectTargets(changes, GRAPH));
  });
});

describe("a Rust target that reaches the web bundle", () => {
  /** The production desktop app, its sources, and the development build of the same crate. */
  const DESKTOP = [
    rule("//packages/tddy-web:code", "js_library", ["//packages/tddy-web:src/index.ts"], ["web"]),
    rule("//packages/tddy-web:dist", "tddy_web_bundle", ["//packages/tddy-web:code"], ["web"]),
    rule("//packages/desktop/src-tauri:desktop", "rust_library", ["//packages/desktop/src-tauri:src/lib.rs"]),
    rule(
      "//packages/desktop/src-tauri:desktop-production-lib",
      "rust_library",
      ["//packages/desktop/src-tauri:src/lib.rs", "//packages/tddy-web:dist"],
      ["manual"],
    ),
    rule(
      "//packages/desktop/src-tauri:desktop-production",
      "rust_binary",
      ["//packages/desktop/src-tauri:desktop-production-lib"],
      ["manual"],
    ),
  ];
  const graph: Graph = { packages: [...GRAPH.packages, "packages/tddy-web", "packages/desktop/src-tauri"], rules: [...GRAPH.rules, ...DESKTOP] };
  const PRODUCTION = ["//packages/desktop/src-tauri:desktop-production-lib", "//packages/desktop/src-tauri:desktop-production"];

  test("is left out of the Rust checks, for a Rust change of its crate as much as for a web change", () => {
    // Given a change to the sources the production lib compiles, the development build compiles too
    const changes = [modified("packages/desktop/src-tauri/src/lib.rs")];

    // Then the selection builds and tests the development targets and names neither production target
    const selection = selectTargets(changes, graph);
    expect(selection.build).toEqual(["//packages/desktop/src-tauri:desktop"]);
    expect([...selection.build, ...selection.test, ...selection.nonhermetic.map((n) => n.label)]).not.toContain("//packages/desktop/src-tauri:desktop-production-lib");
    const scope = changedScope(changes, graph);
    expect([...scope.build, ...scope.check, ...scope.tests, ...scope.link]).toEqual(
      expect.arrayContaining(["//packages/desktop/src-tauri:desktop"]),
    );
    for (const label of PRODUCTION) {
      expect([...scope.build, ...scope.check, ...scope.tests, ...scope.link]).not.toContain(label);
    }
  });

  test("a change of web code only selects nothing for the Rust checks", () => {
    // Given a change to a source of the bundle and nothing else
    const changes = [modified("packages/tddy-web/src/index.ts")];

    // Then no Rust target is built, tested, linked or linted — the web checks own the bundle. The
    // reach is real: two production targets depend on it, and they are the two left out.
    expect(changedScope(changes, graph)).toEqual({
      scope: "none",
      reason: "the change is in 0 package(s), and 2 target(s) elsewhere depend on it",
      build: [],
      check: [],
      tests: [],
      link: [],
    });
    const selection = selectTargets(changes, graph);
    expect([...selection.build, ...selection.test, ...selection.nonhermetic.map((n) => n.label)]).toEqual([]);
  });
});

describe("selection: touched targets and their dependents", () => {
  test("no change selects nothing", () => {
    // When
    const selection = select();

    // Then
    expect(selection).toMatchObject({ mode: "none", build: [], test: [], nonhermetic: [] });
  });

  test("a library source selects the targets reading it and every transitive dependent", () => {
    // When
    const selection = select(modified("packages/core/src/a.rs"));

    // Then
    expect(selection.mode).toBe("affected");
    expect(selection.seeds).toEqual(["//packages/core:src/a.rs"]);
    expect(selection.build).toEqual([
      "//:workspace-cargo-files",
      "//packages/app:app",
      "//packages/app:bin-app",
      "//packages/core:core",
      "//packages/core:core-cargo-files",
    ]);
    expect(selection.test).toEqual(["//packages/app:test-uses-core-files", "//packages/core:core-unit", "//packages/core:test-shape"]);
    expect(selection.nonhermetic).toEqual([]);
  });

  test("an integration-test source selects its test and the file's other readers, not the library", () => {
    // When
    const selection = select(modified("packages/core/tests/shape.rs"));

    // Then
    expect(selection.build).toEqual(["//:workspace-cargo-files", "//packages/core:core-cargo-files"]);
    expect(selection.test).toEqual(["//packages/app:test-uses-core-files", "//packages/core:test-shape"]);
  });

  test("a subpackage file belongs to the subpackage, not to the package above it", () => {
    // When
    const selection = select(modified("packages/core/api/src/lib.rs"));

    // Then
    expect(selection.seeds).toEqual(["//packages/core/api:src/lib.rs"]);
    expect(selection.build).toEqual(["//packages/core/api:api", "//packages/vm:vm"]);
    expect(selection.test).toEqual([]);
  });

  test("a selected non-hermetic test is listed with its capability tag, and a manual target never is", () => {
    // When
    const selection = select(modified("packages/vm/src/lib.rs"));

    // Then
    expect(selection.build).toEqual(["//packages/vm:vm"]);
    expect(selection.nonhermetic).toEqual([
      { tag: "qemu", label: "//packages/vm:nonhermetic-test-boot" },
      { tag: "host-root", label: "//packages/vm:nonhermetic-vm-unit" },
    ]);
  });

  test("a suite of an e2e rig is listed with what it needs of the host alone", () => {
    // Given
    const suite = rule("//packages/e2e/room:nonhermetic-test-room", "rust_test", [], [...NONHERMETIC, "livekit", "e2e"]);

    // When
    const { nonhermetic } = selectTargets([], { packages: ["packages/e2e/room"], rules: [suite] }, { all: true });

    // Then
    expect(nonhermetic).toEqual([{ tag: "livekit", label: suite.label }]);
  });

  test("a non-hermetic test that carries two capabilities is listed once for each", () => {
    // Given a jail test that is a cgroups test on Linux and a seatbelt test on macOS
    const graph: Graph = {
      packages: ["packages/jail"],
      rules: [
        rule("//packages/jail:nonhermetic-test-jail", "rust_test", ["//packages/jail:tests/jail.rs"], [...NONHERMETIC, "cgroups", "seatbelt"]),
      ],
    };

    // When
    const selection = selectTargets([modified("packages/jail/tests/jail.rs")], graph);

    // Then
    expect(selection.nonhermetic).toEqual([
      { tag: "cgroups", label: "//packages/jail:nonhermetic-test-jail" },
      { tag: "seatbelt", label: "//packages/jail:nonhermetic-test-jail" },
    ]);
  });

  test("a file no target reads selects nothing", () => {
    // When
    const selection = select(modified("packages/core/README.md"), modified("docs/dev/guides/bazel.md"));

    // Then
    expect(selection.mode).toBe("none");
  });

  test("a deleted file seeds every target of its package, since one of them may have globbed it", () => {
    // When
    const selection = select(deleted("packages/app/src/old.rs"));

    // Then
    expect(selection.mode).toBe("affected");
    expect(selection.seeds).toEqual(["//packages/app:app", "//packages/app:bin-app", "//packages/app:test-uses-core-files"]);
    expect(selection.build).toEqual(["//packages/app:app", "//packages/app:bin-app"]);
    expect(selection.test).toEqual(["//packages/app:test-uses-core-files"]);
  });

  test("a changed package BUILD.bazel seeds every target of that package", () => {
    // When
    const selection = select(modified("packages/core/api/BUILD.bazel"));

    // Then
    expect(selection.seeds).toEqual(["//packages/core/api:api"]);
    expect(selection.build).toEqual(["//packages/core/api:api", "//packages/vm:vm"]);
  });

  test("a deleted file outside every subpackage seeds the root package, whose globs reach across directories", () => {
    // When
    const selection = select(deleted("packages/gone/src/lib.rs"));

    // Then
    expect(selection.seeds).toEqual(["//:workspace-cargo-files"]);
    expect(selection.build).toEqual(["//:workspace-cargo-files"]);
  });
});

describe("selection: files another package reads by their own label", () => {
  // `packages/web` only exports a file, so it has no rule that seeding the package could reach.
  const EXPORTS: Graph = {
    packages: ["", "packages/web", "packages/engine"],
    rules: [
      rule("//packages/engine:test-parity", "rust_test", ["//packages/engine:tests/parity.rs", "//packages/web:fixtures/order.json"]),
      rule("//packages/engine:test-script", "rust_test", ["//packages/engine:tests/script.rs", "//:web-dev"]),
      rule("//:cargo-files", "filegroup", ["//:Cargo.toml"]),
    ],
  };
  const testsFor = (...changes: Change[]) => selectTargets(changes, EXPORTS).test;
  const added = (path: string): Change => ({ status: "A", path });

  test("deleting an exported file selects its readers", () => {
    // When
    const tests = testsFor(deleted("packages/web/fixtures/order.json"));

    // Then
    expect(tests).toEqual(["//packages/engine:test-parity"]);
  });

  test("renaming an exported file selects the readers of its old name", () => {
    // When — the diff runs with --no-renames: a deletion and an addition
    const tests = testsFor(deleted("packages/web/fixtures/order.json"), added("packages/web/fixtures/sort-order.json"));

    // Then
    expect(tests).toEqual(["//packages/engine:test-parity"]);
  });

  test("deleting any other file of an exporting package selects the readers of its exports", () => {
    // When
    const tests = testsFor(deleted("packages/web/src/App.tsx"));

    // Then
    expect(tests).toEqual(["//packages/engine:test-parity"]);
  });

  test("changing the BUILD.bazel of an exporting package selects the readers of its exports", () => {
    // When
    const tests = testsFor(modified("packages/web/BUILD.bazel"));

    // Then
    expect(tests).toEqual(["//packages/engine:test-parity"]);
  });

  test("deleting a file of the root package selects its readers, and not those of other root files", () => {
    // When
    const readFile = testsFor(deleted("web-dev"));
    const unreadFile = testsFor(deleted("docs/old.md"));

    // Then
    expect(readFile).toEqual(["//packages/engine:test-script"]);
    expect(unreadFile).toEqual([]);
  });
});

describe("acceptance list", () => {
  const selection: Selection = {
    mode: "affected",
    reason: "1 seed",
    seeds: ["//packages/vm:src/lib.rs"],
    build: ["//packages/vm:vm"],
    test: ["//packages/vm:vm-unit"],
    nonhermetic: [
      { tag: "qemu", label: "//packages/vm:nonhermetic-test-boot" },
      { tag: "host-root", label: "//packages/vm:nonhermetic-vm-unit" },
    ],
  };

  test("builds, then tests, then non-hermetic tests — qemu ones as qemu-test, others with their tag", () => {
    // When
    const list = toAcceptanceList(selection);

    // Then
    expect(directives(list)).toEqual([
      "build //packages/vm:vm",
      "test //packages/vm:vm-unit",
      "qemu-test //packages/vm:nonhermetic-test-boot",
      "nonhermetic-test host-root //packages/vm:nonhermetic-vm-unit",
    ]);
  });

  test("every line is in the grammar scripts/bazel-acceptance.sh parses", () => {
    // Given
    const grammar = /^(build \S+|test \S+|qemu-test \S+|nonhermetic-test \S+ \S+)$/;

    // When
    const lines = directives(toAcceptanceList(selectTargets([], GRAPH, { all: true })));

    // Then
    expect(lines.length).toBeGreaterThan(0);
    for (const line of lines) expect(line).toMatch(grammar);
  });

  test("the list's header comment states the mode and the reason", () => {
    // When
    const list = toAcceptanceList(selection);

    // Then
    expect(list.split("\n")[0]).toMatch(/^# .*affected.*1 seed/);
  });

  test("an empty selection has no directive", () => {
    // When
    const list = toAcceptanceList(select());

    // Then
    expect(directives(list)).toEqual([]);
  });
});

describe("query parser", () => {
  test("reads main-repository rules with their class, tags and inputs, and the packages they live in", () => {
    // Given
    const text = [
      JSON.stringify({
        type: "RULE",
        rule: {
          name: "//packages/vm:nonhermetic-test-boot",
          ruleClass: "rust_test",
          attribute: [
            { name: "tags", type: "STRING_LIST", stringListValue: ["external", "nonhermetic", "qemu"] },
            { name: "crate_root", type: "LABEL", stringValue: "//packages/vm:tests/boot.rs" },
          ],
          ruleInput: ["//packages/vm:tests/boot.rs", "//packages/vm:vm", "@crates//:serde"],
        },
      }),
      JSON.stringify({ type: "RULE", rule: { name: "//:workspace-cargo-files", ruleClass: "filegroup", ruleInput: [] } }),
      "",
    ].join("\n");

    // When
    const graph = parseQueryJsonl(text);

    // Then
    expect(graph.rules).toEqual([
      {
        label: "//packages/vm:nonhermetic-test-boot",
        kind: "rust_test",
        tags: ["external", "nonhermetic", "qemu"],
        inputs: ["//packages/vm:tests/boot.rs", "//packages/vm:vm", "@crates//:serde"],
        sources: [],
      },
      { label: "//:workspace-cargo-files", kind: "filegroup", tags: [], inputs: [], sources: [] },
    ]);
    expect([...graph.packages].sort()).toEqual(["", "packages/vm"]);
  });

  test("a captured sample of this repository's real query parses into rules that reach their sources", () => {
    // Given
    const text = readFileSync(join(import.meta.dir, "fixtures", "bazel-query-sample.jsonl"), "utf8");

    // When
    const graph = parseQueryJsonl(text);

    // Then
    const library = graph.rules.find((r) => r.label === "//packages/tddy-git-exec:tddy-git-exec");
    expect(library?.kind).toBe("rust_library");
    expect(library?.inputs).toContain("//packages/tddy-git-exec:src/lib.rs");
    expect(graph.packages).toContain("packages/tddy-git-exec");
  });

  test("a modified source in the captured sample selects its library's unit test", () => {
    // Given
    const graph = parseQueryJsonl(readFileSync(join(import.meta.dir, "fixtures", "bazel-query-sample.jsonl"), "utf8"));

    // When
    const selection = selectTargets([modified("packages/tddy-git-exec/src/lib.rs")], graph);

    // Then
    expect(selection.build).toContain("//packages/tddy-git-exec:tddy-git-exec");
    expect(selection.test).toContain("//packages/tddy-git-exec:tddy-git-exec-unit");
  });
});

describe("command line", () => {
  test("a pull request names the master ref, the head, the query and the list", () => {
    // When
    const args = parseCliArgs(["--master", "origin/master", "--head", "abc123", "--query", "q.jsonl", "--out", "list.txt"]);

    // Then
    expect(args).toEqual({ all: false, master: "origin/master", head: "abc123", query: "q.jsonl", out: "list.txt" });
  });

  test("--all needs only the query and the list", () => {
    // When
    const args = parseCliArgs(["--all", "--query", "q.jsonl", "--out", "list.txt"]);

    // Then
    expect(args).toEqual({ all: true, query: "q.jsonl", out: "list.txt" });
  });

  test("a selection of the changed code names its directory instead of the list", () => {
    expect(parseCliArgs(["--all", "--query", "q.jsonl", "--changed-out", "dir"])).toEqual({ all: true, query: "q.jsonl", changedOut: "dir" });
  });

  test.each([
    [["--bogus"]],
    [["--all", "--query", "q", "--out", "o", "--changed-out", "d"]],
    [["--all", "--master", "origin/master", "--query", "q", "--out", "o"]],
    [["--master", "origin/master", "--query", "q", "--out", "o"]],
    [["--all", "--query", "q"]],
    [["--all", "--all", "--query", "q", "--out", "o"]],
    [["--all", "--query", "q", "--query", "r", "--out", "o"]],
    [["--all", "--out", "o", "--query"]],
  ])("%j is refused with the usage text", (argv) => {
    // When
    const parse = () => parseCliArgs(argv);

    // Then
    expect(parse).toThrow("usage:");
  });

  test("git's NUL-separated name-status becomes changes: A and D kept, every other status a modification", () => {
    // Given
    const output = ["M", "packages/core/src/a.rs", "T", "scripts/link", "D", "gone.rs", "A", "dir with space/new.rs", ""].join("\0");

    // When
    const changes = parseNameStatus(output);

    // Then
    expect(changes).toEqual([
      { status: "M", path: "packages/core/src/a.rs" },
      { status: "M", path: "scripts/link" },
      { status: "D", path: "gone.rs" },
      { status: "A", path: "dir with space/new.rs" },
    ]);
  });

  test("an empty diff is no change", () => {
    // When
    const changes = parseNameStatus("");

    // Then
    expect(changes).toEqual([]);
  });
});
