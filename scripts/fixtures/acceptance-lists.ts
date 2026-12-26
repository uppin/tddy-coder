import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const LISTS = join(import.meta.dir, "..", "..", "bazel", "acceptance");

/** Every line of every acceptance list, split into words, comments left out. */
export function acceptanceLines(): string[][] {
  return readdirSync(LISTS)
    .filter((name) => name.endsWith(".txt"))
    .flatMap((name) => readFileSync(join(LISTS, name), "utf8").split("\n"))
    .map((line) => line.replace(/#.*/, "").trim())
    .filter((line) => line !== "")
    .map((line) => line.split(/\s+/));
}

/** The test files the lists leave out of Bazel, under any of `paths` (a package or one file). */
export function excludedUnder(...paths: string[]): string[] {
  return acceptanceLines()
    .filter(([directive]) => directive === "excluded")
    .map(([, file]) => file)
    .filter((file) => paths.some((path) => file === path || file.startsWith(`${path}/`)))
    .sort();
}
