import { afterEach, describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { classifyChangedFiles, runCli } from "./ci-web-only";
import { readWorkspace, type Workspace } from "./web-affected";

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

  workspace(): Workspace {
    return readWorkspace(this.root);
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
    expect(classifyChangedFiles(["scripts/web-ci.ts"], workspace)).toBe("web-only");
    expect(classifyChangedFiles(["bun.lock"], workspace)).toBe("web-only");
    expect(classifyChangedFiles([".github/workflows/web.yml"], workspace)).toBe("web-only");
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
