import { describe, expect, test } from "bun:test";
import { lockDisagreements, unlistedInstallScripts, withoutRegistryAddresses } from "./web-lockfile";

/**
 * `bun.lock` is where the versions of the npm packages are decided; `pnpm-lock.yaml` is derived from
 * it for Bazel. `scripts/web-lockfile.ts write` derives it, `check` proves the two still agree.
 */

const aBunLock = (packages: Record<string, string>) =>
  `{
  "lockfileVersion": 1,
  "packages": {
${Object.entries(packages)
  .map(([name, version]) => `    "${name}": ["${name}@${version}", "", {}, "sha512-${name}"],`)
  .join("\n")}
  }
}`;

const aPnpmLock = (...packages: string[]) =>
  ["lockfileVersion: '9.0'", "packages:", ...packages.flatMap((name) => [`  ${name.startsWith("@") ? `'${name}'` : name}:`, "    resolution: {integrity: sha512-x}"])].join("\n");

describe("the lock Bazel reads", () => {
  test("agrees when it names the versions bun.lock names", () => {
    const bunLock = aBunLock({ react: "19.2.4", "@types/react": "19.2.0" });

    expect(lockDisagreements(bunLock, aPnpmLock("react@19.2.4", "@types/react@19.2.0"))).toEqual([]);
  });

  test("names a package whose version differs, with both versions", () => {
    const bunLock = aBunLock({ react: "19.2.4" });

    expect(lockDisagreements(bunLock, aPnpmLock("react@19.1.0"))).toEqual(["react: bun.lock has 19.2.4, pnpm-lock.yaml has 19.1.0"]);
  });

  test("names a package bun.lock does not have", () => {
    const bunLock = aBunLock({ react: "19.2.4" });

    expect(lockDisagreements(bunLock, aPnpmLock("react@19.2.4", "left-pad@1.3.0"))).toEqual(["left-pad: 1.3.0 is only in pnpm-lock.yaml"]);
  });

  test("holds no registry address after it is written", () => {
    const derived = "    resolution: {integrity: sha512-x, tarball: https://registry.example.test/react/-/react-19.2.4.tgz}";

    expect(withoutRegistryAddresses(derived)).toBe("    resolution: {integrity: sha512-x}");
  });
});

describe("npm packages with an install script", () => {
  const installed = [
    { name: "cypress", scripts: { postinstall: "node index.js --exec install" } },
    { name: "react", scripts: { build: "make" } },
  ];

  test("pass when each one is listed with how it is covered", () => {
    expect(unlistedInstallScripts(installed, { cypress: "a Bazel download" })).toEqual([]);
  });

  test("are named when one is not listed", () => {
    expect(unlistedInstallScripts(installed, {})).toEqual(["cypress"]);
  });

  test("do not include packages that only have scripts of their own development", () => {
    expect(unlistedInstallScripts([installed[1]], {})).toEqual([]);
  });
});
