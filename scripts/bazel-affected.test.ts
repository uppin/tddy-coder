import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import {
  type Change,
  changedScope,
  type Graph,
  parseCliArgs,
  parseNameStatus,
  parseQueryJsonl,
  type Rule,
} from "./bazel-affected";

/**
 * The checks of bazel.yml build, lint and test the changed Rust code and what depends on it. The selection is pure: these
 * tests feed it a change list and a graph, with no git, GitHub or Bazel.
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
    "host-tests": inCore("nonhermetic-test-size"),
    "livekit-tests": [],
  };
  /** What a change to the production code of `core` selects: the package, and what uses it. */
  const CORE_AND_DEPENDENTS = {
    scope: "changed" as const,
    reason: "the change is in 1 package(s), and 2 target(s) elsewhere depend on it",
    build: ["//packages/app:app", "//packages/app:test-installer", ...ALL_OF_CORE.build],
    check: ALL_OF_CORE.check,
    tests: ["//packages/app:test-installer", ...ALL_OF_CORE.tests],
    link: [],
    "host-tests": ALL_OF_CORE["host-tests"],
    "livekit-tests": [],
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

describe("the tests that need host tools", () => {
  const onHost = (name: string, ...capabilities: string[]): Rule => ({
    ...rule(`//packages/core:nonhermetic-test-${name}`, "rust_test", [`//packages/core:tests/${name}.rs`, "//packages/core:core"], [...NONHERMETIC, ...capabilities]),
    sources: [`//packages/core:tests/${name}.rs`],
  });
  const RUN_ON_CI = [onHost("tmux", "host-tools"), onHost("root", "host-root"), onHost("jail", "cgroups"), onHost("either-jail", "cgroups", "seatbelt")];
  const STAY_OFF = [
    onHost("room", "livekit"),
    onHost("boot", "qemu"),
    onHost("page", "host-tools", "web"),
    onHost("program", "host-tools", "web-rust"),
    onHost("tmux-room", "host-tools", "livekit"),
    onHost("tmux-guest", "host-tools", "qemu"),
    onHost("macos-jail", "seatbelt"),
  ];
  const USES_CORE: Rule = {
    ...rule("//packages/app:nonhermetic-test-tabs", "rust_test", ["//packages/app:tests/tabs.rs", "//packages/core:core"], [...NONHERMETIC, "host-tools"]),
    sources: ["//packages/app:tests/tabs.rs"],
  };
  const HOSTED: Graph = {
    packages: ["", "packages/core", "packages/app"],
    rules: [
      { ...rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs"]), sources: ["//packages/core:src/lib.rs"] },
      ...RUN_ON_CI,
      ...STAY_OFF,
      USES_CORE,
    ],
  };
  const labels = (rules: Rule[]) => rules.map((r) => r.label).sort();
  const selectionOf = (...changes: Change[]) => changedScope(changes, HOSTED);

  test("of a changed package and of what depends on it are listed to run with the host's tools", () => {
    // When
    const selected = selectionOf(modified("packages/core/src/lib.rs"));

    // Then
    expect(selected["host-tests"]).toEqual(labels([...RUN_ON_CI, USES_CORE]));
  });

  test("are still linked by the required checks, and are in none of their runs", () => {
    // When
    const { build, check, tests, link } = selectionOf(modified("packages/core/src/lib.rs"));

    // Then
    // Of the targets of this package, the one tagged `web` belongs to the web checks
    const ofCore = labels([...RUN_ON_CI, ...STAY_OFF].filter((r) => !r.tags.includes("web")));
    expect({ check, tests, link }).toEqual({ check: ["//packages/core:core", ...ofCore].sort(), tests: [], link: [USES_CORE.label] });
    expect(build).toEqual(["//packages/app:nonhermetic-test-tabs", "//packages/core:core", ...ofCore].sort());
  });

  test("a changed one is selected alone", () => {
    expect(selectionOf(modified("packages/core/tests/tmux.rs"))["host-tests"]).toEqual(["//packages/core:nonhermetic-test-tmux"]);
  });

  test("a changed test that needs a server, a guest or macOS is not listed", () => {
    expect(selectionOf(modified("packages/core/tests/macos-jail.rs"), modified("packages/core/tests/room.rs"))["host-tests"]).toEqual([]);
  });

  test("are all listed when everything is selected", () => {
    expect(changedScope([], HOSTED, { all: true })["host-tests"]).toEqual(labels([...RUN_ON_CI, USES_CORE]));
  });
});

describe("the tests that need a LiveKit server", () => {
  const nonhermetic = (pkg: string, name: string, ...tags: string[]): Rule => ({
    ...rule(`//packages/${pkg}:nonhermetic-test-${name}`, "rust_test", [`//packages/${pkg}:tests/${name}.rs`, "//packages/core:core"], [...NONHERMETIC, ...tags]),
    sources: [`//packages/${pkg}:tests/${name}.rs`],
  });
  const ROOM = nonhermetic("core", "room", "livekit");
  const USES_CORE = nonhermetic("app", "call", "livekit");
  /** Each needs something besides the server, or runs in another check. */
  const NOT_THERE = [
    nonhermetic("core", "rig", "livekit", "e2e"),
    nonhermetic("core", "page", "livekit", "web"),
    nonhermetic("core", "program", "livekit", "web-rust"),
    nonhermetic("core", "guest", "livekit", "qemu"),
    nonhermetic("core", "tmux-room", "livekit", "host-tools"),
    nonhermetic("core", "root-room", "livekit", "host-root"),
    nonhermetic("core", "jail-room", "livekit", "cgroups"),
    nonhermetic("core", "tmux", "host-tools"),
    { ...nonhermetic("core", "hermetic"), tags: ["livekit"] },
  ];
  const WITH_ROOMS: Graph = {
    packages: ["", "packages/core", "packages/app"],
    rules: [
      { ...rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs"]), sources: ["//packages/core:src/lib.rs"] },
      ROOM,
      ...NOT_THERE,
      USES_CORE,
    ],
  };
  const selectionOf = (...changes: Change[]) => changedScope(changes, WITH_ROOMS);

  test("of a changed package and of what depends on it are listed to run against a server", () => {
    // When
    const selected = selectionOf(modified("packages/core/src/lib.rs"));

    // Then
    expect(selected["livekit-tests"]).toEqual([USES_CORE.label, ROOM.label]);
  });

  test("are still linked by the required checks, and are in none of their runs", () => {
    // When
    const { tests, link } = selectionOf(modified("packages/core/src/lib.rs"));

    // Then
    expect(link).toContain(USES_CORE.label);
    expect(tests).not.toContain(ROOM.label);
  });

  test("a changed one is selected alone", () => {
    expect(selectionOf(modified("packages/core/tests/room.rs"))["livekit-tests"]).toEqual([ROOM.label]);
  });

  test("a changed one that needs more than the server, or is an e2e rig, is not listed", () => {
    const changes = ["rig", "page", "program", "guest", "tmux-room", "root-room", "jail-room", "tmux", "hermetic"];

    expect(selectionOf(...changes.map((name) => modified(`packages/core/tests/${name}.rs`)))["livekit-tests"]).toEqual([]);
  });

  test("none of them is offered the host's tools as well", () => {
    const { "host-tests": onHost, "livekit-tests": withServer } = changedScope([], WITH_ROOMS, { all: true });

    expect(withServer).toEqual([USES_CORE.label, ROOM.label]);
    expect(onHost).toEqual(["//packages/core:nonhermetic-test-tmux"]);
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

    // Then the selection names the development target and neither production target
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
      "host-tests": [],
      "livekit-tests": [],
    });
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
    const scope = changedScope([modified("packages/tddy-git-exec/src/lib.rs")], graph);

    // Then
    expect(scope.build).toContain("//packages/tddy-git-exec:tddy-git-exec");
    expect(scope.tests).toContain("//packages/tddy-git-exec:tddy-git-exec-unit");
  });
});

describe("command line", () => {
  test("a pull request names the master ref, the head, the query and the directory of the lists", () => {
    // When
    const args = parseCliArgs(["--master", "origin/master", "--head", "abc123", "--query", "q.jsonl", "--changed-out", "dir"]);

    // Then
    expect(args).toEqual({ all: false, master: "origin/master", head: "abc123", query: "q.jsonl", changedOut: "dir" });
  });

  test("--all needs only the query and the directory", () => {
    // When
    const args = parseCliArgs(["--all", "--query", "q.jsonl", "--changed-out", "dir"]);

    // Then
    expect(args).toEqual({ all: true, query: "q.jsonl", changedOut: "dir" });
  });

  test.each([
    [["--bogus"]],
    [["--all", "--query", "q", "--out", "o"]],
    [["--all", "--master", "origin/master", "--query", "q", "--changed-out", "d"]],
    [["--master", "origin/master", "--query", "q", "--changed-out", "d"]],
    [["--all", "--query", "q"]],
    [["--all", "--all", "--query", "q", "--changed-out", "d"]],
    [["--all", "--query", "q", "--query", "r", "--changed-out", "d"]],
    [["--all", "--changed-out", "d", "--query"]],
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

describe("a change of the root files that only says something about crates of this workspace", () => {
  const python = (name: string, inputs: string[], tags: string[] = []) => rule(`//tools/guard:${name}`, "python_test", inputs, tags);
  /** A workspace with tests that read all of it: one of a crate's, and Python tests of the whole graph. */
  const WHOLE: Graph = {
    packages: ["", "packages/core", "packages/app", "tools/guard"],
    rules: [
      { ...rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs"]), sources: ["//packages/core:src/lib.rs"] },
      rule("//packages/core:test-shape", "rust_test", ["//packages/core:tests/shape.rs", "//packages/core:core"]),
      { ...rule("//packages/app:app", "rust_library", ["//packages/app:src/lib.rs"]), sources: ["//packages/app:src/lib.rs"] },
      rule("//packages/app:test-members", "rust_test", ["//packages/app:app", "//:workspace-cargo-files"]),
      rule("//:workspace-cargo-files", "filegroup", ["//:Cargo.lock", "//:Cargo.toml", "//packages/core:core-cargo-files"]),
      rule("//:flat_dependency_rules", "genquery", ["//packages/core:BUILD.bazel"]),
      python("guard_test", ["//:Cargo.toml", "//:flat_dependency_rules"]),
      python("lines_test", ["//tools/guard:lines.py"]),
      python("web_guard_test", ["//:web-packages.json"], ["web"]),
    ],
  };
  const READERS = ["//packages/app:test-members", "//tools/guard:guard_test", "//tools/guard:lines_test"];
  const ROOT_FILES = [modified("Cargo.lock"), modified("Cargo.toml"), modified("BUILD.bazel")];
  const narrow = { narrow: true as const };

  test.each(ROOT_FILES)("%o runs the tests that read the whole workspace, and links and lints no crate for it", (change) => {
    const scope = changedScope([change], WHOLE, { workspace: narrow });

    expect({ scope: scope.scope, tests: scope.tests, check: scope.check, link: scope.link }).toEqual({ scope: "changed", tests: READERS, check: [], link: [] });
  });

  test("the crate that changed is selected beside them, as for any change", () => {
    const changes = [...ROOT_FILES, modified("packages/core/Cargo.toml")];

    const scope = changedScope(changes, WHOLE, { workspace: narrow });

    expect(scope.check).toEqual(["//packages/core:core", "//packages/core:test-shape"]);
    expect(scope.tests).toEqual([...READERS, "//packages/core:test-shape"].sort());
    expect(scope.reason).toBe("the change is in 1 package(s), and the root files say something only about crates of this workspace, so what reads the whole workspace runs");
  });

  test.each(["packages/core/BUILD.bazel", "packages/core/Cargo.toml"])("%s alone runs the tests of the dependencies between targets beside the crate's own", (path) => {
    const scope = changedScope([modified(path)], WHOLE, { workspace: narrow });

    expect(scope.tests).toEqual(["//packages/core:test-shape", "//tools/guard:guard_test", "//tools/guard:lines_test"]);
    expect(scope.check).toEqual(["//packages/core:core", "//packages/core:test-shape"]);
  });

  test("the BUILD.bazel of a package without Rust selects nothing", () => {
    const graph = { ...WHOLE, packages: [...WHOLE.packages, "packages/page"], rules: [...WHOLE.rules, rule("//packages/page:page", "js_library", ["//packages/page:index.ts"], ["web"])] };

    const scope = changedScope([modified("packages/page/BUILD.bazel")], graph, { workspace: narrow });

    expect({ build: scope.build, tests: scope.tests }).toEqual({ build: [], tests: [] });
  });

  test("the code of a crate alone runs no test of the whole workspace", () => {
    expect(changedScope([modified("packages/core/src/lib.rs")], WHOLE, { workspace: narrow }).tests).toEqual(["//packages/core:test-shape"]);
  });

  test.each([...ROOT_FILES, modified("packages/core/Cargo.toml")])("%o selects everything when the comparison says so, and says why", (change) => {
    const workspace = { narrow: false as const, reason: "the third-party crate libc is newly asked for" };

    const scope = changedScope([change], WHOLE, { workspace });

    expect({ scope: scope.scope, reason: scope.reason }).toEqual({ scope: "everything", reason: workspace.reason });
    expect(scope.check).toContain("//packages/app:app");
  });

  test.each(ROOT_FILES)("%o selects everything when nothing has compared the files", (change) => {
    expect(changedScope([change], WHOLE).scope).toBe("everything");
  });

  test("another file that changes every target still does", () => {
    expect(changedScope([...ROOT_FILES, modified("MODULE.bazel")], WHOLE, { workspace: narrow }).reason).toBe("MODULE.bazel");
  });
});
