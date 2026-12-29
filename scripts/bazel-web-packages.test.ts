import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Every web package has Bazel targets, `Web lint` type-checks them, and the packages whose tests are
 * not type-checked yet are a list that only gets shorter.
 */

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => readFileSync(join(ROOT, path), "utf8");

/** Packages with a `package.json` that `library-packages` leaves out, and why. */
const WITHOUT_TARGETS: Record<string, string> = {
  "tddy-desktop": "holds no TypeScript of its own",
};

const webPackages = () =>
  readdirSync(join(ROOT, "packages")).filter((name) => existsSync(join(ROOT, "packages", name, "package.json")) && !(name in WITHOUT_TARGETS));
const buildFile = (name: string) => (existsSync(join(ROOT, "packages", name, "BUILD.bazel")) ? text(`packages/${name}/BUILD.bazel`) : "");

/** Nobody adds a line: a change that makes the tests of a package type-check deletes its line here and in its BUILD.bazel. */
const TESTS_NOT_TYPE_CHECKED = ["tddy-session-create-web", "tddy-session-web", "tddy-terminal-web", "tddy-web", "tddy-workspace-web"];
const exclusionOf = (name: string) => buildFile(name).match(/tests_not_type_checked\s*=\s*"([^"]+)"/)?.[1];

describe("the web packages under Bazel", () => {
  test("each one declares its targets with tddy_web_package", () => {
    expect(webPackages().filter((name) => !buildFile(name).includes("tddy_web_package("))).toEqual([]);
  });

  test("each one is in exactly one of the two lists the guard reads", () => {
    // Given — each list feeds both a genquery of the guard and its JSON, so a package cannot be
    // missing from one of them.
    const listed = [text("BUILD.bazel"), text("tools/web-dependencies/BUILD.bazel")].flatMap(
      (build) =>
        build.match(/^(?:MORE_)?WEB_PACKAGES = \[\n((?:    "[^"]+",\n)+)/m)?.[1]
          ?.match(/"([^"]+)"/g)?.map((name) => name.slice(1, -1)) ?? [],
    );

    // Then
    expect(listed.sort()).toEqual(webPackages().sort());
  });

  test("the packages whose tests are not type-checked are the known ones", () => {
    expect(webPackages().filter((name) => exclusionOf(name) !== undefined).sort()).toEqual(TESTS_NOT_TYPE_CHECKED);
  });

  test("each of those names the backlog entry that ends it", () => {
    const entries = TESTS_NOT_TYPE_CHECKED.map((name) => exclusionOf(name) ?? `${name} names none`);

    expect(entries.filter((entry) => !existsSync(join(ROOT, entry)))).toEqual([]);
  });

  test("one package keeps its tests out of its tsconfig, and no other", () => {
    expect(webPackages().filter((name) => buildFile(name).includes("tests_not_in_tsconfig"))).toEqual(["tddy-livekit-rpc-web"]);
  });

  test("no Cypress suite is among the sources a package ships", () => {
    expect(existsSync(join(ROOT, "packages/tddy-terminal-web/src/engine/terminalEngineAttachContract.ts"))).toBe(false);
  });
});

describe("Web lint", () => {
  test("builds every type check, which it finds by its tag", () => {
    // Given
    const typeChecks = text("bazel/web.bzl").split(/^ +ts_project\($/m).slice(1).map((body) => body.split(/^ +\)$/m)[0]);

    // Then
    expect(typeChecks.length).toBeGreaterThan(0);
    expect(typeChecks.filter((body) => !/^ +tags = _TYPE_CHECK,$/m.test(body))).toEqual([]);
    expect(text("bazel/web.bzl")).toContain('_TYPE_CHECK = ["web", "types"]');
    expect(text(".github/workflows/bazel-web.yml")).toContain("--build_tag_filters=types");
  });

  test("is a check of the web workflow, and of no other", () => {
    const names = (file: string) => Object.values((Bun.YAML.parse(text(`.github/workflows/${file}`)) as { jobs: Record<string, { name?: string }> }).jobs).map((job) => job.name);

    expect(names("bazel-web.yml")).toContain("Web lint");
    const others = readdirSync(join(ROOT, ".github/workflows")).filter((file) => file !== "bazel-web.yml");
    expect(others.flatMap(names)).not.toContain("Web lint");
  });
});
