/**
 * Splits a Bazel acceptance selection (`scripts/bazel-affected.ts` writes it) into the lists the shards of
 * the `Bazel` check build and test.
 *
 *   bun scripts/bazel-shards.ts --selection affected.txt --shard 2 --of 4 --out shard.txt
 *
 * A package's lines stay together, because its targets share most of what they compile. Packages are
 * weighed by the tests they run and dealt heaviest first to the lightest shard, ties by name, so one
 * selection always splits the same way. Of two shards that run equally many tests, the one with fewer
 * lines takes the next package, so packages with no test to run are spread too.
 *
 * The CLI (the shard jobs of .github/workflows/bazel.yml) writes shard `--shard` of `--of` (from 1) to
 * `--out` and prints `targets=<count>`, the line the workflow appends to $GITHUB_OUTPUT. An empty shard
 * is an empty file, which scripts/bazel-acceptance.sh refuses: the workflow skips it on `targets=0`.
 */

import { readFileSync, writeFileSync } from "node:fs";

/** One shard's acceptance list, as lines. It may be empty: an empty shard has nothing to do. */
export type Shard = string[];

type Package = { name: string; lines: string[]; tests: number };

/** The package of a list line, `<directive> … <label>`: `test //packages/a:b` is in `//packages/a`. */
function packageOfLine(line: string): string {
  const label = line.trim().split(/\s+/).at(-1) ?? "";
  if (!label.startsWith("//") || !label.includes(":")) {
    throw new Error(`bazel-shards: no Bazel label ends the line '${line}'`);
  }
  return label.slice(0, label.indexOf(":"));
}

/** The lines grouped by package, heaviest first, ties by name. */
function packagesOf(lines: string[]): Package[] {
  const byName = new Map<string, string[]>();
  for (const line of lines) {
    const name = packageOfLine(line);
    byName.set(name, [...(byName.get(name) ?? []), line]);
  }
  return [...byName]
    .map(([name, own]) => ({ name, lines: [...own].sort(), tests: own.filter((line) => line.startsWith("test ")).length }))
    .sort((a, b) => b.tests - a.tests || (a.name < b.name ? -1 : 1));
}

/** `lines` (`<directive> … <label>`) in `count` shards. */
export function splitIntoShards(lines: string[], count: number): Shard[] {
  if (!Number.isInteger(count) || count < 1) throw new Error(`bazel-shards: ${count} is not a number of shards`);
  const shards = Array.from({ length: count }, () => ({ lines: [] as string[], tests: 0 }));
  for (const pkg of packagesOf(lines)) {
    const lightest = shards.reduce((best, shard) =>
      shard.tests < best.tests || (shard.tests === best.tests && shard.lines.length < best.lines.length) ? shard : best,
    );
    lightest.lines.push(...pkg.lines);
    lightest.tests += pkg.tests;
  }
  return shards.map((shard) => shard.lines);
}

/** The lines of an acceptance list that name a target: no comments, no blank lines. */
export function targetLines(list: string): string[] {
  return list
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"));
}

const USAGE = "usage: bun scripts/bazel-shards.ts --selection <list> --shard <i> --of <n> --out <list>";

/** What the CLI was asked for. */
export type CliArgs = { selection: string; shard: number; of: number; out: string };

/** Parse the CLI arguments; throws with the usage text on an unknown, missing, repeated or bad one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const flags = ["--selection", "--shard", "--of", "--out"];
  const values = new Map<string, string>();
  for (let i = 0; i < argv.length; i += 2) {
    if (!flags.includes(argv[i]) || values.has(argv[i]) || argv[i + 1] === undefined) {
      throw new Error(`bazel-shards: unexpected argument '${argv[i]}'\n${USAGE}`);
    }
    values.set(argv[i], argv[i + 1]);
  }
  const [selection, shard, of, out] = flags.map((flag) => values.get(flag));
  const [index, count] = [Number(shard), Number(of)];
  if (!selection || !out || !Number.isInteger(index) || !Number.isInteger(count) || index < 1 || index > count) {
    throw new Error(`bazel-shards: wrong arguments\n${USAGE}`);
  }
  return { selection, shard: index, of: count, out };
}

if (import.meta.main) {
  let args: CliArgs;
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  const shard = splitIntoShards(targetLines(readFileSync(args.selection, "utf8")), args.of)[args.shard - 1];
  const list = shard.map((line) => `${line}\n`).join("");
  writeFileSync(args.out, list);
  process.stderr.write(`bazel-shards: shard ${args.shard}/${args.of} has ${shard.length} line(s)\n${list}`);
  process.stdout.write(`targets=${shard.length}\n`);
}
