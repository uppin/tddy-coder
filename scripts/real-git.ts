import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { delimiter, join } from "node:path";

/**
 * The real git, for repo-tooling scripts that inspect the real checkout (tracked-file scans,
 * generated-code gates, web CI range diffs). The dev shell puts the SSH fixture's `git` shim
 * first on PATH, and the stub behind it cannot read a real repository's binary index — so a
 * bare `"git"` would refuse or misread. This resolves the first `git` outside the fixture
 * directory instead. Product tests never use this: their git comes from `TDDY_GIT_BIN`.
 */
export function realGitPath(): string {
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (dir.includes("tests/fixtures/bin")) continue;
    const candidate = join(dir, "git");
    try {
      if (existsSync(candidate)) return candidate;
    } catch {
      // A racing PATH entry disappears; keep looking.
    }
  }
  return "git";
}

/** The files of the revision `rev` of the repository at `cwd`: a path's text, or `undefined` when the revision has none. */
export function filesAt(rev: string, cwd: string): (path: string) => string | undefined {
  return (path) => {
    try {
      return execFileSync(realGitPath(), ["show", `${rev}:${path}`], { cwd, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
    } catch {
      return undefined;
    }
  };
}

/** Run the real git in `cwd` and return its stdout. */
export function git(args: string[], cwd: string): string {
  return execFileSync(realGitPath(), args, { cwd, encoding: "utf8" });
}
