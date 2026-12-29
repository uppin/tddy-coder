import { afterEach, describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { classifyChangedFiles, readRepository, type Repository, RUST_TEST_INPUTS, runCli } from "./ci-web-only";
import { readWorkspace } from "./web-workspace";

/**
 * The web-only classifier (#ci-web-only 1/1): a PR whose diff cannot change a Rust outcome runs
 * no Rust CI, and its web shards use the master snapshot binaries. Fail-closed is the point —
 * any path the classifier does not recognise, and an empty diff, means full CI.
 *
 * Plan: docs/dev/1-WIP/2026-12-12-ci-web-only-snapshot.md (AC1–AC3, AC6)
 */

class AWorkspaceRepo {
  readonly root = mkdtempSync(join(tmpdir(), "ci-web-only-"));
  private readonly members: string[] = [];
  private readonly crates: string[] = [];

  constructor() {
    this.writeCargoManifest();
  }

  withPackage(name: string): this {
    const dir = `packages/${name}`;
    mkdirSync(join(this.root, dir), { recursive: true });
    writeFileSync(join(this.root, dir, "package.json"), JSON.stringify({ name }));
    this.members.push(dir);
    writeFileSync(
      join(this.root, "package.json"),
      JSON.stringify({ private: true, workspaces: this.members }),
    );
    return this;
  }

  withCrate(dir: string): this {
    this.crates.push(dir);
    this.writeCargoManifest();
    return this;
  }

  workspace(): Repository {
    return readRepository(this.root);
  }

  private writeCargoManifest(): void {
    writeFileSync(join(this.root, "Cargo.toml"), `[workspace]\nmembers = ${JSON.stringify(this.crates)}\n`);
  }

  dispose(): void {
    rmSync(this.root, { recursive: true, force: true });
  }
}

let repo: AWorkspaceRepo | undefined;
afterEach(() => repo?.dispose());

function aRepo(): AWorkspaceRepo {
  repo = new AWorkspaceRepo().withPackage("tddy-web").withPackage("tddy-session-web");
  return repo;
}

describe("web-only classification", () => {
  test("classifies a diff touching only web workspace packages as web-only", () => {
    // Given
    const workspace = aRepo().workspace();

    // When
    const mode = classifyChangedFiles(["packages/tddy-web/src/App.tsx"], workspace);

    // Then
    expect(mode).toBe("web-only");
  });

  test("classifies web CI inputs and root JS manifests as web-only", () => {
    // Given
    const workspace = aRepo().workspace();

    // When / Then
    expect(classifyChangedFiles(["scripts/web-workspace.ts"], workspace)).toBe("web-only");
    expect(classifyChangedFiles(["bun.lock"], workspace)).toBe("web-only");
    expect(classifyChangedFiles([".github/workflows/bazel-web.yml"], workspace)).toBe("web-only");
  });

  test("a Rust crate path forces full", () => {
    // Given
    const workspace = aRepo().workspace();

    // When
    const mode = classifyChangedFiles(
      ["packages/tddy-web/src/App.tsx", "packages/tddy-daemon/src/main.rs"],
      workspace,
    );

    // Then
    expect(mode).toBe("full");
  });

  test("a proto, Cargo, toolchain or CI-machinery path forces full", () => {
    // Given
    const workspace = aRepo().workspace();

    // When / Then — each of these can change a Rust outcome or the gate itself
    expect(classifyChangedFiles(["packages/tddy-service/proto/daemon.proto"], workspace)).toBe("full");
    expect(classifyChangedFiles(["Cargo.lock"], workspace)).toBe("full");
    expect(classifyChangedFiles(["flake.nix"], workspace)).toBe("full");
    expect(classifyChangedFiles([".github/workflows/ci.yml"], workspace)).toBe("full");
    expect(classifyChangedFiles([".github/workflows/build-gate.yml"], workspace)).toBe("full");
    expect(classifyChangedFiles(["scripts/ci-profile.sh"], workspace)).toBe("full");
  });

  test("an unknown path and an empty diff force full", () => {
    // Given
    const workspace = aRepo().workspace();

    // When / Then
    expect(classifyChangedFiles(["tools/some-new-thing/run.sh"], workspace)).toBe("full");
    expect(classifyChangedFiles([], workspace)).toBe("full");
  });

  test("a diff of only docs and markdown is docs-only; docs plus web is web-only", () => {
    // Given
    const workspace = aRepo().workspace();

    // When / Then
    expect(classifyChangedFiles(["docs/dev/guides/ci.md"], workspace)).toBe("docs-only");
    expect(classifyChangedFiles(["docs/dev/guides/ci.md", "packages/tddy-web/src/App.tsx"], workspace)).toBe(
      "web-only",
    );
  });

  test("--all reports full, so master pushes and dispatches never take a fast path", () => {
    // Given
    const root = aRepo().root;

    // When
    const line = runCli(["--all"], root, () => {
      throw new Error("changedFilesBetween must not be called for --all");
    }, () => {
      throw new Error("mergeBaseBetween must not be called for --all");
    });

    // Then
    expect(line).toBe("mode=full");
  });
});

const ROOT = join(import.meta.dir, "..");

/** The `BUILD.bazel` of each JS workspace package that has one, with the package's directory. */
const webPackageBuildFiles = readWorkspace(ROOT)
  .packages.map((pkg) => ({ dir: pkg.dir, build: join(ROOT, pkg.dir, "BUILD.bazel") }))
  .filter(({ build }) => existsSync(build))
  .map(({ dir, build }) => ({ dir, text: readFileSync(build, "utf8").replace(/#.*/g, "") }));

/** The repo-relative paths those packages hand to Bazel's Rust tests. */
const exportedToRustTests = webPackageBuildFiles.flatMap(({ dir, text }) =>
  [...text.matchAll(/exports_files\(\s*\[([^\]]*)\]/g)].flatMap(([, list]) =>
    [...list.matchAll(/"([^"]+)"/g)].map(([, file]) => `${dir}/${file}`),
  ),
);

describe("a web package's file that a Rust test reads", () => {
  test.each([...RUST_TEST_INPUTS])("%s forces full, alone or beside web changes", (fixture) => {
    // Given
    const workspace = readRepository(ROOT);

    // When / Then — an edit, a deletion and a rename all list the path
    expect(classifyChangedFiles([fixture], workspace)).toBe("full");
    expect(classifyChangedFiles(["packages/tddy-web/src/App.tsx", fixture], workspace)).toBe("full");
  });

  test("a web package's BUILD.bazel, which says what the Rust tests see, forces full", () => {
    // Given
    const workspace = aRepo().workspace();

    // When
    const mode = classifyChangedFiles(["packages/tddy-web/BUILD.bazel"], workspace);

    // Then
    expect(mode).toBe("full");
  });

  test("an ordinary web-only diff still skips the Rust jobs", () => {
    // Given
    const workspace = readRepository(ROOT);

    // When
    const mode = classifyChangedFiles(
      [
        "packages/tddy-web/src/App.tsx",
        "packages/tddy-web/package.json",
        "packages/tddy-web/cypress/support/fixtures/another-fixture.json",
        "packages/tddy-session-create-web/src/index.ts",
        "packages/tddy-workqueue-web/src/index.ts",
      ],
      workspace,
    );

    // Then
    expect(mode).toBe("web-only");
  });

  test("every file a web package exports to Bazel is listed as a Rust input", () => {
    // Then
    expect(exportedToRustTests.length).toBeGreaterThan(0);
    expect(exportedToRustTests.filter((file) => !RUST_TEST_INPUTS.includes(file))).toEqual([]);
  });

  test("a web package's BUILD.bazel hands files to the Rust tests by exports_files alone, which the check above reads", () => {
    // When
    const rules = webPackageBuildFiles.flatMap(({ text }) => [...text.matchAll(/^(\w+)\(/gm)].map(([, rule]) => rule));

    // Then: exports_files — the enumeration the two tests above check — and the bundle target of
    // tddy-web, whose inputs are tagged `web` and which the Rust checks leave out
    // (scripts/bazel-affected.ts). `tddy_web_package` declares the package's own targets,
    // `tddy_component_tests` its component groups, `tddy_storybook_specs` its end-to-end test, and `js_library` the Cypress drivers another
    // package's specs import, all tagged `web`, which the Rust checks leave out. `tddy_storybook_bundle`, the
    // `js_binary` that runs it and the `python_test` that reads its index are tagged `web` too. Any other rule kind could hide a file the
    // enumeration misses.
    expect([...new Set(rules)].sort()).toEqual(["exports_files", "js_binary", "js_library", "load", "python_test", "tddy_component_tests", "tddy_storybook_bundle", "tddy_storybook_specs", "tddy_web_bundle", "tddy_web_package"]);
  });

  test("every listed Rust input exists, so a renamed one cannot leave the list behind", () => {
    // Then
    expect(RUST_TEST_INPUTS.filter((file) => !existsSync(join(ROOT, file)))).toEqual([]);
  });
});

describe("a path inside a Cargo workspace member", () => {
  const aRepoWithADesktopCrate = () => aRepo().withPackage("tddy-desktop").withCrate("packages/tddy-desktop/src-tauri");

  test.each([
    "packages/tddy-desktop/src-tauri/src/lib.rs",
    "packages/tddy-desktop/src-tauri/Cargo.toml",
    "packages/tddy-desktop/src-tauri/tauri.conf.json",
  ])("is never web, though a JS package holds the crate: %s forces full", (path) => {
    // Given
    const workspace = aRepoWithADesktopCrate().workspace();

    // When
    const mode = classifyChangedFiles(["packages/tddy-web/src/App.tsx", path], workspace);

    // Then
    expect(mode).toBe("full");
  });

  test("forces full when it is markdown too: a crate can compile it in", () => {
    // Given
    const workspace = aRepoWithADesktopCrate().workspace();

    // When
    const mode = classifyChangedFiles(["packages/tddy-desktop/src-tauri/README.md"], workspace);

    // Then
    expect(mode).toBe("full");
  });

  test("does not take the JS package around it along: its package.json alone is web-only", () => {
    // Given
    const workspace = aRepoWithADesktopCrate().workspace();

    // When
    const mode = classifyChangedFiles(["packages/tddy-desktop/package.json"], workspace);

    // Then
    expect(mode).toBe("web-only");
  });

  test("forces full for every member of this repository", () => {
    // Given
    const repository = readRepository(ROOT);

    // When
    const taken = repository.cargoMembers.filter(
      (member) => classifyChangedFiles([`${member}/src/lib.rs`], repository) !== "full",
    );

    // Then
    expect(repository.cargoMembers).toContain("packages/tddy-desktop/src-tauri");
    expect(taken).toEqual([]);
  });
});
