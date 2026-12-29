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
const TESTS_NOT_TYPE_CHECKED = ["tddy-session-create-web", "tddy-session-web", "tddy-web", "tddy-workspace-web"];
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

  test("none loads a module with require in a unit test, where the load counts against the test's time limit", () => {
    // Given
    const unitTests = webPackages().flatMap((name) =>
      [...new Bun.Glob("src/**/*.test.{ts,tsx}").scanSync(join(ROOT, "packages", name))].map((file) => `packages/${name}/${file}`),
    );

    // Then
    expect(unitTests.length).toBeGreaterThan(0);
    expect(unitTests.filter((file) => /\brequire\(/.test(text(file)))).toEqual([]);
  });
});

describe("the config files of the packages with component tests", () => {
  const CONFIG_FILE = /^(cypress\.config|playwright\.config|vite.*\.config)\.ts$/;
  /** What `tddy_component_tests` puts in every `:types_configs`. */
  const ALWAYS_CHECKED = ["cypress.config.ts", "vite.config.ts"];
  const withComponentTests = () => webPackages().filter((name) => buildFile(name).includes("tddy_component_tests("));
  const configFilesOf = (name: string) => readdirSync(join(ROOT, "packages", name)).filter((file) => CONFIG_FILE.test(file));
  const checkedConfigsOf = (name: string) => {
    const call = buildFile(name).split("tddy_component_tests(")[1];
    const further = call.match(/config_srcs\s*=\s*(?:glob\()?\[([^\]]*)\]/)?.[1].match(/"([^"]+)"/g) ?? [];
    return [...ALWAYS_CHECKED, ...further.map((file) => file.slice(1, -1))];
  };

  test("the macro checks the Cypress and Vite configs of every one of them", () => {
    // Given
    const macro = text("bazel/web.bzl").split("def tddy_component_tests(")[1].split(/^def /m)[0];

    // Then
    expect(macro).toContain('name = "types_configs",');
    expect(macro).toContain(`srcs = [${ALWAYS_CHECKED.map((file) => `"${file}"`).join(", ")}] + config_srcs,`);
  });

  test("each Cypress, Vite and Playwright config belongs to its :types_configs", () => {
    // Given
    const configs = withComponentTests().flatMap((name) => configFilesOf(name).map((file) => ({ name, file })));

    // When
    const unchecked = configs.filter(({ name, file }) => !checkedConfigsOf(name).includes(file));

    // Then
    expect(configs.length).toBeGreaterThan(0);
    expect(unchecked.map(({ name, file }) => `packages/${name}/${file}`)).toEqual([]);
  });
});

describe("Web lint", () => {
  /** The calls of a rule or macro in bazel/web.bzl, each as the text between its parentheses. */
  const callsOf = (rule: string) => text("bazel/web.bzl").split(new RegExp(`^ +${rule}\\($`, "m")).slice(1).map((body) => body.split(/^ +\)$/m)[0]);
  const emitsNothing = (call: string) => /^ +no_emit = True,$/m.test(call);
  const hasTheTag = (call: string) => /^ +tags = _TYPE_CHECK,$/m.test(call);

  test("builds every type check, which it finds by its tag", () => {
    // Given
    const declarations = callsOf("ts_project").filter((call) => !emitsNothing(call));

    // Then
    expect(declarations.length).toBeGreaterThan(0);
    expect(declarations.filter((call) => !hasTheTag(call))).toEqual([]);
    expect(text("bazel/web.bzl")).toContain('_TYPE_CHECK = ["web", "types"]');
    expect(text(".github/workflows/bazel-web.yml")).toContain("--build_tag_filters=types");
  });

  test("runs the compiler over what emits nothing, which a plain build of a ts_project does not", () => {
    // Given
    const withoutOutput = callsOf("ts_project").filter(emitsNothing);
    const askedFor = callsOf("native\\.filegroup").filter((call) => /^ +output_group = "typecheck",$/m.test(call));

    // Then
    expect(withoutOutput).toHaveLength(1);
    expect(withoutOutput[0]).toContain('name = name + "_tsc",');
    expect(askedFor).toHaveLength(1);
    expect(askedFor[0]).toContain('srcs = [":" + name + "_tsc"],');
    expect(hasTheTag(askedFor[0])).toBe(true);
  });

  test("is a check of the web workflow, and of no other", () => {
    const names = (file: string) => Object.values((Bun.YAML.parse(text(`.github/workflows/${file}`)) as { jobs: Record<string, { name?: string }> }).jobs).map((job) => job.name);

    expect(names("bazel-web.yml")).toContain("Web lint");
    const others = readdirSync(join(ROOT, ".github/workflows")).filter((file) => file !== "bazel-web.yml");
    expect(others.flatMap(names)).not.toContain("Web lint");
  });
});
