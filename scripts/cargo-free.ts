/**
 * The guard that keeps cargo from building this repository's Rust. It reads how things are
 * built, not the word: Cargo.toml and Cargo.lock are what Bazel resolves the crates from, and
 * the product still builds its users' cargo projects.
 *
 *   bun scripts/cargo-free.ts [<root>]   # prints each build as file:line: command, exits 1 on one
 *
 * Scan covers git-tracked workflows and actions, the root scripts, shell and TypeScript scripts
 * under scripts/ and packages/, and every package.json's scripts. Test files, fixtures and
 * node_modules are left out. There is no list of excused files: a cargo build anywhere in the
 * scan is a failure.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "./real-git";

export type CargoBuild = { file: string; line: number; command: string };

type Tok = { text: string; line: number };

/** Subcommands that read metadata or talk to the registry and compile nothing. */
const NON_BUILDING = new Set([
  "metadata",
  "tree",
  "search",
  "help",
  "login",
  "logout",
  "owner",
  "yank",
  "config",
  "--version",
  "-V",
]);

/** Flags of cargo whose next token is the flag's value, not the subcommand. */
const VALUE_FLAGS = new Set([
  "--config",
  "--manifest-path",
  "--target-dir",
  "--target",
  "--profile",
  "--color",
  "--message-format",
  "--exclude",
  "--package",
  "--features",
]);

/** Commands a cargo command may sit behind (`./dev cargo test`, `sudo cargo …`). */
function isWrapper(tok: Tok): boolean {
  return (
    ["sudo", "time", "env", "nice", "stdbuf", "nohup", "setsid", "xargs", "command", "exec"].includes(tok.text) ||
    tok.text === "./dev" ||
    tok.text.endsWith("/dev")
  );
}

const ENV_ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/;

/**
 * Split shell text into command segments, keeping every token's line. Command substitutions
 * (`$(…)`, backticks) and a quoted `-c` string are command contexts of their own and are
 * scanned as segments too. Comments, quotes and `\`-newline continuations are handled.
 */
function shellSegments(text: string, startLine: number, out: Tok[][], depth: number): void {
  let line = startLine;
  let i = 0;
  let seg: Tok[] = [];
  let cur = "";
  let curLine = -1;
  let curQuoted = false;
  const flushTok = () => {
    if (cur) {
      seg.push({ text: cur, line: curLine });
      cur = "";
      curLine = -1;
      curQuoted = false;
    }
  };
  const flushSeg = () => {
    flushTok();
    if (seg.length) {
      out.push(seg);
      seg = [];
    }
  };

  while (i < text.length) {
    const c = text[i];
    if (c === "\\" && text[i + 1] === "\n") {
      i += 2;
      line++;
      continue;
    }
    if (c === "\n") {
      flushSeg();
      line++;
      i++;
      continue;
    }
    if (c === ";" || c === "&" || c === "|" || c === "(" || c === ")") {
      flushSeg();
      i++;
      continue;
    }
    // A comment runs from a `#` at a token start to the end of the line.
    if (c === "#" && cur === "" && (seg.length === 0 || /\s/.test(text[i - 1] ?? " "))) {
      while (i < text.length && text[i] !== "\n") i++;
      continue;
    }
    if (c === " " || c === "\t" || c === "\r") {
      flushTok();
      i++;
      continue;
    }
    if (curLine < 0) curLine = line;
    if (c === "'") {
      curQuoted = true;
      cur += c;
      i++;
      while (i < text.length && text[i] !== "'") {
        cur += text[i];
        i++;
      }
      cur += "'";
      i++;
      continue;
    }
    if (c === '"') {
      curQuoted = true;
      cur += c;
      i++;
      while (i < text.length && text[i] !== '"') {
        if (text[i] === "\\" && text[i + 1]) {
          cur += text[i] + text[i + 1];
          i += 2;
          continue;
        }
        if (text[i] === "\n") {
          cur += text[i];
          line++;
          i++;
          continue;
        }
        if ((text[i] === "$" && text[i + 1] === "(") || text[i] === "`") {
          const [inner, end] = commandSubstitution(text, i);
          if (depth < 8) shellSegments(inner, line, out, depth + 1);
          line += (inner.match(/\n/g) ?? []).length;
          cur += '""';
          i = end;
          continue;
        }
        cur += text[i];
        i++;
      }
      cur += '"';
      i++;
      continue;
    }
    if ((c === "$" && text[i + 1] === "(") || c === "`") {
      const [inner, end] = commandSubstitution(text, i);
      flushTok();
      if (depth < 8) shellSegments(inner, line, out, depth + 1);
      line += (inner.match(/\n/g) ?? []).length;
      i = end;
      continue;
    }
    cur += c;
    i++;
  }
  flushSeg();
  void curQuoted;
}

/** The inner text of `$(…)`, `` `…` `` or `${…}`-free backticks at `start`, and the index past its end. */
function commandSubstitution(text: string, start: number): [string, number] {
  const backtick = text[start] === "`";
  const openEnd = backtick ? start + 1 : start + 2; // past ` or past $(
  let depth = 1;
  let i = openEnd;
  while (i < text.length && depth > 0) {
    if (!backtick && text[i] === "(") depth++;
    if (!backtick && text[i] === ")") depth--;
    if (backtick && text[i] === "`") depth--;
    if (depth === 0) break;
    if (text[i] === "\\") i++;
    i++;
  }
  return [text.slice(openEnd, i), Math.min(i + 1, text.length)];
}

/** The subcommand word after `cargo`, past a `+toolchain` and the flags. */
function subcommandAfter(tokens: Tok[], from: number): string | undefined {
  let k = from;
  while (k < tokens.length && (tokens[k].text.startsWith("+") || tokens[k].text.startsWith("-"))) {
    if (VALUE_FLAGS.has(tokens[k].text)) k++;
    k++;
  }
  return tokens[k]?.text;
}

function analyzeSegment(seg: Tok[], file: string, out: CargoBuild[], depth: number): void {
  // A quoted `-c` string (bash -c '…', sh -c "…") is a script of its own.
  for (let k = 0; k < seg.length; k++) {
    if (seg[k].text === "-c" && seg[k + 1] && /^['"]/.test(seg[k + 1].text) && seg[k + 1].text.length >= 2 && depth < 8) {
      const inner = seg[k + 1].text.slice(1, -1).replace(/\\(["'])/g, "$1");
      const nested: Tok[][] = [];
      shellSegments(inner, seg[k].line, nested, depth + 1);
      for (const s of nested) analyzeSegment(s, file, out, depth + 1);
    }
  }

  for (let k = 0; k < seg.length; k++) {
    if (seg[k].text !== "cargo") continue;
    const prev = seg[k - 1];
    const commandPosition =
      k === 0 ||
      (prev !== undefined && (ENV_ASSIGNMENT.test(prev.text) || isWrapper(prev) || /["']/.test(prev.text) || prev.text.startsWith("$")));
    if (!commandPosition) break; // one cargo word per segment is decided at the first eligible one
    const sub = subcommandAfter(seg, k + 1);
    if (sub === undefined) break; // a bare `cargo` word: a case pattern or a name, not an invocation
    if (NON_BUILDING.has(sub)) break;
    out.push({ file, line: seg[k].line, command: seg.slice(k).map((t) => t.text).join(" ") });
    break;
  }
}

function scanShell(text: string, file: string, startLine: number, out: CargoBuild[]): void {
  const segments: Tok[][] = [];
  shellSegments(text, startLine, segments, 0);
  for (const seg of segments) analyzeSegment(seg, file, out, 0);
}

/** The `run` values of a workflow or an action: plain scalars and `|`/`>` blocks. */
function scanYaml(text: string, file: string, out: CargoBuild[]): void {
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^(\s*)(?:-\s*)?run:\s*(.*)$/);
    if (!m) continue;
    const rest = m[2].trim();
    if (/^[|>][+-]?$/.test(rest)) {
      const content: string[] = [];
      let blockIndent = -1;
      for (let j = i + 1; j < lines.length; j++) {
        const l = lines[j];
        if (l.trim() === "") {
          content.push("");
          continue;
        }
        const indent = (l.match(/^\s*/) ?? [""])[0].length;
        if (blockIndent < 0) blockIndent = indent;
        if (indent < blockIndent) break;
        content.push(l.slice(blockIndent));
      }
      scanShell(content.join("\n"), file, i + 2, out);
    } else {
      let scalar = rest;
      if (
        (scalar.startsWith("'") && scalar.endsWith("'") && scalar.length >= 2) ||
        (scalar.startsWith('"') && scalar.endsWith('"') && scalar.length >= 2)
      ) {
        scalar = scalar.slice(1, -1);
      }
      scanShell(scalar, file, i + 1, out);
    }
  }
}

/** A package.json's `scripts` values, each at the line it is written on. */
function scanPackageJson(text: string, file: string, out: CargoBuild[]): void {
  let scripts: Record<string, unknown>;
  try {
    scripts = (JSON.parse(text) as { scripts?: Record<string, unknown> }).scripts ?? {};
  } catch {
    return;
  }
  const lines = text.split("\n");
  for (const cmd of Object.values(scripts)) {
    if (typeof cmd !== "string") continue;
    const raw = JSON.stringify(cmd).slice(1, -1);
    const idx = lines.findIndex((l) => l.includes(raw) || l.includes(cmd));
    scanShell(cmd, file, idx >= 0 ? idx + 1 : 1, out);
  }
}

function lineOf(text: string, index: number): number {
  let line = 1;
  for (let i = 0; i < index && i < text.length; i++) {
    if (text[i] === "\n") line++;
  }
  return line;
}

/** Comments replaced by spaces (newlines kept), so strings and line numbers survive. */
function stripTypeScriptComments(text: string): string {
  let out = "";
  let i = 0;
  let inString: string | null = null;
  while (i < text.length) {
    const c = text[i];
    const n = text[i + 1] ?? "";
    if (inString) {
      if (c === "\\") {
        out += c + n;
        i += 2;
        continue;
      }
      if (c === inString) inString = null;
      out += c;
      i++;
      continue;
    }
    if (c === "/" && n === "/") {
      while (i < text.length && text[i] !== "\n") i++;
      continue;
    }
    if (c === "/" && n === "*") {
      i += 2;
      while (i < text.length && !(text[i] === "*" && text[i + 1] === "/")) {
        if (text[i] === "\n") out += "\n";
        i++;
      }
      i += 2;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") inString = c;
    out += c;
    i++;
  }
  return out;
}

/** The string literals of an array, from its first `"`, up to the first non-string element. */
function stringArrayItems(text: string, from: number): string[] {
  const items: string[] = [];
  let p = from;
  for (;;) {
    while (p < text.length && /\s/.test(text[p])) p++;
    if (text[p] !== '"') break;
    let value = "";
    p++;
    while (p < text.length && text[p] !== '"') {
      if (text[p] === "\\" && text[p + 1]) {
        value += text[p + 1];
        p += 2;
        continue;
      }
      value += text[p];
      p++;
    }
    p++;
    items.push(value);
    while (p < text.length && /\s/.test(text[p])) p++;
    if (text[p] === ",") {
      p++;
      continue;
    }
    break;
  }
  return items;
}

/**
 * The identifier a `(` belongs to, scanned backwards (so no regex walks a long line):
 * `Bun.spawnSync(` → "Bun.spawnSync".
 */
function callNameBefore(text: string, open: number): string {
  let p = open - 1;
  let name = "";
  while (p >= 0 && /[A-Za-z0-9_.$]/.test(text[p])) {
    name = text[p] + name;
    p--;
  }
  return name;
}

function scanTypeScript(text: string, file: string, out: CargoBuild[]): void {
  const source = stripTypeScriptComments(text);

  // Plain character scans: a backtracking regex over a long line of minified source never ends.
  let at = source.indexOf('"cargo"');
  while (at >= 0) {
    let before = at - 1;
    while (before >= 0 && /\s/.test(source[before])) before--;
    let after = at + '"cargo"'.length;
    while (after < source.length && /\s/.test(source[after])) after++;
    if (source[before] === "[") {
      // An array literal whose first element is "cargo": a spawned command. A command has a
      // subcommand (or at least a flag) as a literal of its own; ["cargo"] alone is a name.
      const items = stringArrayItems(source, before + 1);
      if (items.length >= 2) out.push({ file, line: lineOf(source, before), command: items.join(" ") });
    } else if (source[before] === "(" && source[after] === "," ) {
      // ("cargo", […]) as the argument of a call that spawns a program.
      let p = after + 1;
      while (p < source.length && /\s/.test(source[p])) p++;
      if (source[p] === "[") {
        const name = callNameBefore(source, before);
        if (/spawn|exec|run/i.test(name)) {
          const items = ["cargo", ...stringArrayItems(source, p + 1)];
          if (items.length >= 2) out.push({ file, line: lineOf(source, before), command: items.join(" ") });
        }
      }
    }
    at = source.indexOf('"cargo"', at + 1);
  }

  // A `$`-tagged template literal is a shell command line.
  let tick = source.indexOf("$`");
  while (tick >= 0) {
    const close = source.indexOf("`", tick + 2);
    if (close < 0) break;
    scanShell(source.slice(tick + 2, close), file, lineOf(source, tick), out);
    tick = source.indexOf("$`", close + 1);
  }
}

/** What the guard reads: workflows and actions, root scripts, shell and TypeScript scripts, package.json scripts. */
function isScanned(file: string): boolean {
  if (file === ".env" || /(^|\/)(node_modules|target|dist)(\/|$)/.test(file)) return false;
  if (/(^|\/)(tests?|specs?|fixtures?|__tests__)(\/|$)/.test(file)) return false;
  if (/\.test\.|\.spec\./.test(file)) return false;
  if (file.startsWith(".github/")) return /\.ya?ml$/.test(file);
  if (!file.includes("/")) {
    // The root scripts: extensionless (`dev`, `release`, `test`) or `.sh`. Manifests, lock files
    // and markdown at the root are data, not commands.
    const base = file.slice(file.lastIndexOf("/") + 1);
    return !base.slice(1).includes(".") || file.endsWith(".sh");
  }
  if (file.endsWith(".sh")) return true;
  if (file.endsWith(".ts")) return true;
  if (file.endsWith("package.json")) return true;
  return false;
}

function scanFile(absPath: string, file: string, out: CargoBuild[]): void {
  const text = readFileSync(absPath, "utf8");
  if (file.endsWith(".yml") || file.endsWith(".yaml")) scanYaml(text, file, out);
  else if (file.endsWith("package.json")) scanPackageJson(text, file, out);
  else if (file.endsWith(".ts")) scanTypeScript(text, file, out);
  else scanShell(text, file, 1, out);
}

/** How the repository at `root` builds its Rust: the files the guard read, and every cargo build in them. */
export function cargoBuildsOf(root: string): { files: string[]; builds: CargoBuild[] } {
  const tracked = git(["ls-files"], root)
    .split("\n")
    .filter((file) => file && isScanned(file));
  const builds: CargoBuild[] = [];
  for (const file of tracked) {
    try {
      scanFile(join(root, file), file, builds);
    } catch {
      // A tracked file that cannot be read is not a cargo build; the next one decides.
    }
  }
  return { files: tracked, builds };
}

/** How `text` (the named file) builds Rust with cargo. */
export function cargoBuildsIn(file: string, text: string): CargoBuild[] {
  const builds: CargoBuild[] = [];
  if (file.endsWith(".yml") || file.endsWith(".yaml")) scanYaml(text, file, builds);
  else if (file.endsWith("package.json")) scanPackageJson(text, file, builds);
  else if (file.endsWith(".ts")) scanTypeScript(text, file, builds);
  else scanShell(text, file, 1, builds);
  return builds;
}

if (import.meta.main) {
  const root = process.argv[2] ?? process.cwd();
  const { builds } = cargoBuildsOf(root);
  for (const build of builds) console.log(`${build.file}:${build.line}: ${build.command}`);
  if (builds.length > 0) process.exit(1);
}
