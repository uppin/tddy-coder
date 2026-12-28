import { describe, expect, test } from "bun:test";
import { git } from "./real-git";

/**
 * bun installs the JavaScript packages of this repository and runs their programs. Nothing calls npm,
 * npx, yarn or corepack: not a script, a workflow, a `package.json`, a Bazel file or a Rust program.
 */

const ROOT = `${import.meta.dir}/..`;

/** What can run a program. Rust is read for the programs it starts, since its prompts name other projects' commands. */
const FILES = ["*.sh", "*.ts", "*.tsx", "*.js", "*.mjs", "*.cjs", "*.yml", "*.yaml", "*.nix", "*.bzl", "*.bazel", "*.toml", "*.rs", "*Dockerfile*", "*package.json"];
const TOOL = "(?:npm|npx|yarn|corepack)";
/** The tool as a program of its own: `spawn("npx", …)`, `Command::new("npm")`. */
const STARTED = new RegExp(`(?:\\w*(?:spawn|exec)\\w*(?:Sync)?|Command::new)\\(\\s*\\[?\\s*["'\`](?:[^"'\`]*/)?${TOOL}["'\` ]`);
/** The tool where a shell command starts: `npx x`, `a && npm ci`, `"script": "yarn x"`, `run: npm ci`. */
const COMMAND = new RegExp(`(?:^|["'\`;&|(]|\\brun:|\\bexec|\\btime|\\benv|\\./dev|\\w=\\S*)\\s*${TOOL}\\s+["'$@a-z-]`);
/** Comments, and the titles of tests. */
const PROSE = /^\s*(?:#|\/\/|\/?\*|(?:describe|test|it)(?:\.\w+)*\()/;

const isCall = (file: string, line: string) =>
  !PROSE.test(line) && (STARTED.test(line) || (!file.endsWith(".rs") && COMMAND.test(line)));

const list = (...arguments_: string[]) => git(arguments_, ROOT).split("\n").filter(Boolean);

/** Tracked files that can run a program, the ones without an extension included when they start with `#!`. */
function programs(): string[] {
  const scripts = list("grep", "-lE", "^#!.*(sh|node|bun|python3?)$", "--", ":!*.*");
  return [...new Set([...list("ls-files", "--", ...FILES), ...scripts])].filter((file) => file !== "scripts/no-npm-no-yarn.test.ts");
}

/** The lines that name one of the tools, as `file:line:text`. */
const linesNamingATool = () => list("grep", "-nIwE", "npm|npx|yarn|corepack");

describe("npm and yarn", () => {
  test("nothing in the repository calls them", () => {
    const files = programs();

    expect(files).toEqual(expect.arrayContaining(["web-dev", "package.json", "scripts/run-ci-script-checks.sh", ".github/workflows/ci.yml"]));
    const calls = linesNamingATool().filter((found) => {
      const [, file, line] = found.match(/^([^:]+):\d+:(.*)$/)!;
      return files.includes(file) && isCall(file, line);
    });
    expect(calls).toEqual([]);
  });

  test.each([
    ["a.sh", "npm install --prefix x"],
    ["a.sh", "exec npx http-server"],
    ["a.sh", "cd web && yarn build"],
    ["a.sh", "CI=1 npm ci"],
    ["a.yml", "        run: ./dev npm ci"],
    ["package.json", `    "e2e": "start 'npx http-server -p 1'",`],
    ["a.mjs", `const run = spawn("npx", [`],
    ["a.rs", `Command::new("npm").arg("ci")`],
  ])("in %s, `%s` is a call", (file, line) => {
    expect(isCall(file, line)).toBe(true);
  });

  test.each([
    ["a.sh", "# npm install is what it replaces"],
    ["a.sh", "echo 'the npm registry'"],
    ["a.ts", `describe("npm tarball urls", () => {`],
    ["a.ts", `const caches = { npm: 0, yarn: 0 };`],
    ["a.bzl", `npm = use_extension("npm")`],
    ["a.rs", `"run the project's tests: npm test"`],
  ])("in %s, `%s` is none", (file, line) => {
    expect(isCall(file, line)).toBe(false);
  });
});
