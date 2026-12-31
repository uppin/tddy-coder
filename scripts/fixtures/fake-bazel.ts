import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * A stand-in Bazel launcher for the tests of the scripts that run Bazel through `scripts/bazel-run.sh`
 * (`TDDY_BAZEL` names it). It records every call and answers each command as the test said.
 */
export type FakeBazel = {
  /** What to add to the script's environment. */
  env: Record<string, string>;
  /** The arguments of every call, startup options left out. */
  calls: () => string[][];
  /** The calls of one Bazel command: `build`, `test`, `cquery`, … */
  callsOf: (command: string) => string[][];
};

type Answers = {
  /** What a command prints: `{ cquery: "…" }`. */
  prints?: Record<string, string>;
  /** The exit status of a command that fails: `{ build: 1 }`. */
  exits?: Record<string, number>;
  /** Targets that do not build, or whose tests fail: a call naming one exits 1. */
  failing?: string[];
  /** What a call naming the argument prints, besides `prints`: `{ "//pkg:target": "error: …" }`. */
  says?: Record<string, string>;
  /** What a command writes to the file `--execution_log_json_file=` names: one entry per program Bazel ran or took from a cache. */
  ran?: Record<string, { mnemonic: string; cacheHit?: boolean }[]>;
  /** Files Bazel "built", by their path under its execution root. */
  built?: Record<string, string>;
  /**
   * What a `build` run with `--show_result` reports, as Bazel does: `{ "//pkg:name": "bazel-out/…/name" }` (a path
   * under the execution root). Each label the call names is printed as `Target <label> up-to-date:` and its path.
   */
  reports?: Record<string, string>;
};
export type { Answers };

export function aFakeBazel({ prints = {}, exits = {}, failing = [], says = {}, built = {}, ran = {}, reports = {} }: Answers = {}): FakeBazel {
  const dir = mkdtempSync(join(tmpdir(), "fake-bazel-"));
  const log = join(dir, "calls");
  const execroot = join(dir, "execroot");
  mkdirSync(execroot);

  for (const [command, text] of Object.entries({ info: `${execroot}\n`, ...prints })) {
    writeFileSync(join(dir, `${command}.out`), text);
  }
  for (const [command, status] of Object.entries(exits)) {
    writeFileSync(join(dir, `${command}.exit`), String(status));
  }
  // Bazel's own format: pretty-printed objects, one after another.
  for (const [command, entries] of Object.entries(ran)) {
    writeFileSync(join(dir, `${command}.log`), entries.map((entry) => JSON.stringify(entry, null, 2)).join(""));
  }
  for (const [path, content] of Object.entries(built)) {
    const file = join(execroot, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, content);
    chmodSync(file, 0o555); // Bazel's outputs are read-only
  }

  writeFileSync(
    join(dir, "reports"),
    Object.entries(reports).map(([label, path]) => `${label}\t${execroot}/${path}\n`).join(""),
  );

  writeFileSync(join(dir, "failing"), failing.map((target) => `${target}\n`).join(""));

  // One line each; a newline inside a text is written out as `\n` and printed back as one.
  writeFileSync(
    join(dir, "says"),
    Object.entries(says).map(([argument, text]) => `${argument}\t${text.replaceAll("\n", "\\n")}\n`).join(""),
  );

  const launcher = join(dir, "bazel");
  writeFileSync(
    launcher,
    [
      "#!/bin/bash",
      // A query file is recorded as the expression it holds: the script deletes it when it ends.
      `{ for a in "$@"; do case "$a" in --query_file=*) a="$(<"\${a#*=}")" ;; esac; printf '%s\\x1f' "$a"; done; printf '\\x1e'; } >> '${log}'`,
      'for a in "$@"; do case "$a" in --*) ;; *) command="$a"; break ;; esac; done',
      `[ -f '${dir}'/"$command.out" ] && cat '${dir}'/"$command.out"`,
      // A build run with --show_result ends by naming the output of each target it was asked for.
      `case " $*" in *" --show_result="*) printf '%s\\n' "$@" | awk -F'\\t' 'NR == FNR { asked[$0]; next } $1 in asked { print "Target " $1 " up-to-date:"; print "  " $2 }' - '${dir}/reports' ;; esac`,
      `for a in "$@"; do case "$a" in --execution_log_json_file=*) [ -f '${dir}'/"$command.log" ] && cp '${dir}'/"$command.log" "\${a#*=}" ;; esac; done`,
      // One process for all arguments and answers: a lint names thousands, and every call runs this.
      `printf '%s\\n' "$@" | awk -F'\\t' 'NR == FNR { asked[$0]; next } $1 in asked { sub(/^[^\\t]*\\t/, ""); gsub(/\\\\n/, "\\n"); print }' - '${dir}/says'`,
      `printf '%s\\n' "$@" | grep -qxFf '${dir}/failing' && exit 1`,
      `[ -f '${dir}'/"$command.exit" ] && exit "$(cat '${dir}'/"$command.exit")"`,
      "exit 0",
      "",
    ].join("\n"),
  );
  chmodSync(launcher, 0o755);

  const calls = () =>
    (existsSync(log) ? readFileSync(log, "utf8") : "")
      .split("\x1e")
      .filter((call) => call !== "")
      .map((call) => call.split("\x1f").slice(0, -1).filter((arg) => arg !== "--nohome_rc" && !arg.startsWith("--bazelrc=")));

  return {
    env: { TDDY_BAZEL: launcher },
    calls,
    callsOf: (command) => calls().filter((call) => call[0] === command),
  };
}
