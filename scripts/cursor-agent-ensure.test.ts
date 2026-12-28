import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** `cursor-agent.sh ensure` asks the unlisted GLM model for one word, because no list shows whether it is there. */

const SCRIPT = join(import.meta.dir, "..", ".agents/skills/cursor-subagent/scripts/cursor-agent.sh");

/** A Cursor CLI that is logged in and, like the real one, answers in print mode only for a folder it may trust. */
const CURSOR_CLI = `#!/usr/bin/env bash
case "$*" in
  --version) echo 2026.12.23 ;;
  status) echo "Logged in" ;;
  --list-models) echo "composer-2.5 - Composer 2.5" ;;
  *--trust*) printf '%s\\n' "$@" > "$ASKED"; pwd > "$ASKED_IN"; [[ -z "$(ls -A)" ]] && : > "$WAS_EMPTY"; echo "$ANSWER" ;;
  *) echo "Workspace Trust Required" >&2; exit 1 ;;
esac
`;

describe("cursor-agent.sh ensure", () => {
  let dir: string;
  let project: string;
  beforeEach(() => {
    dir = realpathSync(mkdtempSync(join(tmpdir(), "cursor-agent-ensure-")));
    project = join(dir, "project");
    mkdirSync(join(dir, "bin"));
    mkdirSync(project);
    writeFileSync(join(project, "a-file"), "");
    writeFileSync(join(dir, "bin/agent"), CURSOR_CLI);
    writeFileSync(join(dir, "bin/jq"), "#!/bin/sh\n");
    for (const tool of ["agent", "jq"]) chmodSync(join(dir, "bin", tool), 0o755);
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  const ensure = (answer: string) =>
    spawnSync("bash", [SCRIPT, "ensure", "local"], {
      cwd: project,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${join(dir, "bin")}:${process.env.PATH}`,
        TMPDIR: dir,
        ANSWER: answer,
        ASKED: join(dir, "asked"),
        ASKED_IN: join(dir, "asked-in"),
        WAS_EMPTY: join(dir, "was-empty"),
      },
    });
  const read = (name: string) => readFileSync(join(dir, name), "utf8").trim();

  test("finds the GLM model from a folder Cursor does not trust yet", () => {
    const run = ensure("ok");

    expect(run.stdout.split("\n")).toContain("GLM_MODEL=glm-5p3-flash");
    expect(run.status).toBe(0);
  });

  test("trusts an empty folder of its own, never the caller's, and removes it", () => {
    ensure("ok");

    expect(read("asked-in")).not.toBe(project);
    expect(read("was-empty")).toBe("");
    expect(spawnSync("test", ["-e", read("asked-in")]).status).toBe(1);
  });

  test("names no GLM model when it does not answer", () => {
    const run = ensure("Cannot use this model: glm-5p3-flash");

    expect(run.stdout.split("\n")).toContain("GLM_MODEL=");
  });
});
