import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The web tests that start Rust programs name them as inputs of their Bazel targets, so a change on
 * either side runs them, and they use the LiveKit server every other check uses.
 */

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => (existsSync(join(ROOT, path)) ? readFileSync(join(ROOT, path), "utf8") : "");
const TESTKIT = "packages/tddy-livekit-rpc-web/cypress/support/livekitDockerTestkit.ts";
const CONTRACT_TEST = "packages/tddy-rust-typescript-tests/tests/echo-unary.test.ts";

describe("web tests that start a Rust program", () => {
  test("of LiveKit take the echo server of the same build", () => {
    expect(text("packages/tddy-livekit-rpc-web/BUILD.bazel")).toMatch(/"\/\/packages\/tddy-livekit[^"]*echo_server"/);
  });

  test("of the TypeScript contract take tddy-coder and the dashboard of the same build", () => {
    const build = text("packages/tddy-rust-typescript-tests/BUILD.bazel");

    expect(build).toMatch(/"\/\/packages\/tddy-coder-cli[^"]*"/);
    expect(build).toContain('"//packages/tddy-web:dist"');
  });

  test("never look for a program in a folder something else filled", () => {
    expect(text("packages/tddy-livekit-rpc-web/cypress.config.ts")).not.toContain("target/debug");
    expect(text(CONTRACT_TEST)).not.toContain("target/debug");
  });

  test("use the pinned LiveKit server", () => {
    expect(text(TESTKIT)).not.toContain("livekit-server:master");
    expect(text(TESTKIT)).toContain(".config/livekit-server.image");
  });

  test("are not run by the plain shards, which have no Rust results", () => {
    expect(text("packages/tddy-livekit-rpc-web/BUILD.bazel")).toContain('"web-rust"');
    expect(text("packages/tddy-rust-typescript-tests/BUILD.bazel")).toContain('"web-rust"');
    expect(text(".github/workflows/bazel-web.yml")).toContain("--build_tag_filters=web,-web-rust --test_tag_filters=web,-component,-web-rust");
  });
});

describe("the job that runs them", () => {
  test("compiles no Rust: it takes the programs from the release build of its own run", () => {
    expect(text(".github/workflows/release-e2e.yml")).toContain("scripts/bazel-web-rust.sh --prebuilt");
  });
});

describe("tddy-rust-typescript-tests", () => {
  test("is type-checked, with the types bun publishes today", () => {
    const { compilerOptions } = JSON.parse(text("packages/tddy-rust-typescript-tests/tsconfig.json"));

    expect(compilerOptions.types).toEqual(["bun"]);
    expect(text("packages/tddy-rust-typescript-tests/BUILD.bazel")).not.toContain("tests_not_type_checked");
  });
});
