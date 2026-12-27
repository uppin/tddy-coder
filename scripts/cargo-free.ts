/**
 * The guard that keeps cargo from building this repository's Rust. It reads how things are
 * built, not the word: Cargo.toml and Cargo.lock are what Bazel resolves the crates from, and
 * the product still builds its users' cargo projects.
 *
 *   bun scripts/cargo-free.ts [<root>]   # prints each build as file:line: command, exits 1 on one
 *
 * It reads the tracked workflows and actions, the root scripts, the shell and TypeScript scripts, the
 * Dockerfiles and every package.json's scripts. Tests and fixtures are left out: they hold cargo
 * commands as data. No file is excused by name. Python and Rust are not read.
 */
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "./real-git";

export type CargoBuild = { file: string; line: number; command: string };

type Word = { text: string; line: number };

/** Subcommands that read metadata or talk to the registry. Any other one compiles, or may. */
const COMPILES_NOTHING = new Set(["metadata", "tree", "search", "help", "login", "logout", "owner", "yank", "config", "locate-project", "pkgid", "version"]);

/** Flags of cargo whose next word is their value, not the subcommand. */
const FLAGS_WITH_A_VALUE = new Set(["--config", "--color", "-C", "-Z"]);

/** What may stand before a command without being one: shell keywords and a Dockerfile's instructions. */
const NOT_A_COMMAND = new Set(["if", "elif", "else", "then", "while", "until", "do", "!", "{", "time", "RUN", "CMD", "ENTRYPOINT"]);

/** Commands whose arguments are text, names or files, never a command to run. */
const TAKES_NO_COMMAND = new Set(["echo", "printf", "grep", "sed", "cat", "for", "case", "cp", "mv", "rm", "ln", "chmod", "which", "type", "[", "[["]);

const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/;
const isCargo = (word: string) => word === "cargo" || word.endsWith("/cargo");
const unquoted = (word: string) => word.replace(/^(["'])(.*)\1$/s, "$2");
const lineBreaks = (text: string) => text.split("\n").length - 1;

/** The text of `$(…)` or `` `…` `` that opens at `start`, and the index past its end. */
function substitution(text: string, start: number): { inner: string; end: number } {
  const backtick = text[start] === "`";
  const from = start + (backtick ? 1 : 2);
  let open = 1;
  let i = from;
  for (; i < text.length; i++) {
    if (text[i] === "\\") i++;
    else if (backtick ? text[i] === "`" : text[i] === ")") open--;
    else if (!backtick && text[i] === "(") open++;
    if (open === 0) break;
  }
  return { inner: text.slice(from, i), end: i + 1 };
}

/**
 * The commands of a shell text, each as its words with their lines. A quoted word keeps its quotes. What a
 * command substitution runs is a command of its own, in double quotes too.
 */
function shellCommands(text: string, firstLine: number): Word[][] {
  const commands: Word[][] = [];
  let words: Word[] = [];
  let word = "";
  let line = firstLine;
  let wordLine = firstLine;
  const add = (piece: string) => {
    if (word === "") wordLine = line;
    word += piece;
    line += lineBreaks(piece);
  };
  const endWord = () => {
    if (word) words.push({ text: word, line: wordLine });
    word = "";
  };
  const endCommand = () => {
    endWord();
    if (words.length > 0) commands.push(words);
    words = [];
  };
  const opensSubstitution = (i: number) => text[i] === "`" || (text[i] === "$" && text[i + 1] === "(");
  const readSubstitution = (i: number) => {
    const { inner, end } = substitution(text, i);
    commands.push(...shellCommands(inner, line));
    add("$()");
    line += lineBreaks(inner);
    return end;
  };

  for (let i = 0; i < text.length; ) {
    const c = text[i];
    if (c === "\\") {
      if (text[i + 1] === "\n") line++;
      else add(text.slice(i, i + 2));
      i += 2;
    } else if (opensSubstitution(i)) {
      i = readSubstitution(i);
    } else if (c === "'") {
      const end = text.indexOf("'", i + 1);
      const stop = end < 0 ? text.length : end + 1;
      add(text.slice(i, stop));
      i = stop;
    } else if (c === '"') {
      add(c);
      i++;
      while (i < text.length && text[i] !== '"') {
        if (opensSubstitution(i)) {
          i = readSubstitution(i);
        } else {
          const length = text[i] === "\\" ? 2 : 1;
          add(text.slice(i, i + length));
          i += length;
        }
      }
      add('"');
      i++;
    } else if (c === "#" && word === "") {
      while (i < text.length && text[i] !== "\n") i++;
    } else if (/[\n;&|()]/.test(c)) {
      endCommand();
      if (c === "\n") line++;
      i++;
    } else if (/\s/.test(c)) {
      endWord();
      i++;
    } else {
      add(c);
      i++;
    }
  }
  endCommand();
  return commands;
}

/** The subcommand cargo is given after `words[cargo]`, past a toolchain and its options. */
function subcommand(words: string[], cargo: number): string | undefined {
  let i = cargo + 1;
  while (/^[+-]/.test(words[i] ?? "")) i += FLAGS_WITH_A_VALUE.has(words[i]) ? 2 : 1;
  return words[i];
}

const builds = (words: string[], cargo: number) => {
  const name = subcommand(words, cargo);
  return name !== undefined && /^[a-z][a-z0-9-]*$/.test(name) && !COMPILES_NOTHING.has(name);
};

function inShell(text: string, file: string, firstLine: number): CargoBuild[] {
  return shellCommands(text, firstLine).flatMap((words) => {
    const plain = words.map((word) => unquoted(word.text));
    const head = plain.findIndex((word) => !NOT_A_COMMAND.has(word) && !ASSIGNMENT.test(word));
    if (head < 0 || TAKES_NO_COMMAND.has(plain[head])) return [];

    // A script handed to a shell: bash -c '…', sh -ec "…", eval "…", trap '…' EXIT.
    const scripts = words.flatMap((word, i) => {
      const isScript = /^["']/.test(word.text) && (/^-[a-z]*c$/.test(plain[i - 1] ?? "") || (i === head + 1 && ["eval", "trap"].includes(plain[head])));
      return isScript ? inShell(plain[i].replace(/\\(["'])/g, "$1"), file, word.line) : [];
    });

    const cargo = plain.findIndex((word, i) => i >= head && isCargo(word) && builds(plain, i));
    const own = cargo < 0 ? [] : [{ file, line: words[cargo].line, command: plain.slice(cargo).join(" ") }];
    return [...own, ...scripts];
  });
}

/** The `run` values of a workflow or an action: plain scalars and `|` or `>` blocks. */
function inYaml(text: string, file: string): CargoBuild[] {
  const lines = text.split("\n");
  const indentOf = (line: string) => line.length - line.trimStart().length;
  return lines.flatMap((line, i) => {
    const run = line.match(/^(\s*(?:-\s*)?)run:\s*(.*)$/);
    if (!run) return [];
    if (!/^[|>]/.test(run[2])) return inShell(unquoted(run[2].trim()), file, i + 1);
    const after = lines.slice(i + 1);
    const end = after.findIndex((next) => next.trim() !== "" && indentOf(next) <= run[1].length);
    return inShell((end < 0 ? after : after.slice(0, end)).join("\n"), file, i + 2);
  });
}

/** A package.json's `scripts`, each at the line it is written on. */
function inPackageJson(text: string, file: string): CargoBuild[] {
  const scripts = (JSON.parse(text) as { scripts?: Record<string, string> }).scripts ?? {};
  const lines = text.split("\n");
  return Object.values(scripts).flatMap((script) => inShell(script, file, lines.findIndex((line) => line.includes(JSON.stringify(script))) + 1));
}

/** A token of TypeScript: a string's or template's value, a name, or one character of punctuation. */
type Token = { kind: "string" | "template" | "name" | "punctuation"; text: string; line: number };

function typeScriptTokens(source: string): Token[] {
  // In order: comments, strings, templates, names and numbers, any other character.
  const TOKEN = /\/\/[^\n]*|\/\*[^]*?\*\/|"(?:\\[^]|[^"\\\n])*"|'(?:\\[^]|[^'\\\n])*'|`(?:\\[^]|[^`\\])*`|[\w$.]+|\S/y;
  const REGEX = /\/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n[])+\/\w*/y;
  const tokens: Token[] = [];
  let line = 1;
  for (let at = 0; at < source.length; ) {
    if (/\s/.test(source[at])) {
      if (source[at] === "\n") line++;
      at++;
      continue;
    }
    // A slash after an operand divides; anywhere else it opens a comment or a regular expression.
    const previous = tokens.at(-1);
    const operand = previous && (previous.kind !== "punctuation" || /[)\]}]/.test(previous.text)) && previous.text !== "return";
    const pattern = source[at] === "/" && !operand && !/[/*]/.test(source[at + 1] ?? "") ? REGEX : TOKEN;
    pattern.lastIndex = at;
    const text = pattern.exec(source)?.[0] ?? source[at];
    const comment = text.startsWith("//") || text.startsWith("/*");
    if (pattern === TOKEN && !comment) {
      const quoted = text.length > 1 && /^["'`]/.test(text);
      const kind = !quoted ? (/^[\w$.]/.test(text) ? "name" : "punctuation") : text[0] === "`" ? "template" : "string";
      tokens.push({ kind, text: quoted ? text.slice(1, -1).replace(/\\(["'`])/g, "$1") : text, line });
    }
    line += lineBreaks(text);
    at += text.length;
  }
  return tokens;
}

function inTypeScript(source: string, file: string): CargoBuild[] {
  const tokens = typeScriptTokens(source);
  return tokens.flatMap((token, i) => {
    if (token.kind !== "string" && token.kind !== "template") return [];
    const before = tokens[i - 1]?.text ?? "";
    const caller = before === "(" ? (tokens[i - 2]?.text ?? "") : "";

    // ["cargo", "build", …] and spawn("cargo", ["build", …]): the literals that follow are its words.
    if (isCargo(token.text) && /^[[(]$/.test(before)) {
      const rest = tokens.slice(i + 1);
      const end = rest.findIndex((next) => next.kind !== "string" && next.text !== "," && next.text !== "[");
      const words = ["cargo", ...rest.slice(0, end < 0 ? undefined : end).filter((next) => next.kind === "string").map((next) => next.text)];
      return builds(words, 0) ? [{ file, line: token.line, command: words.join(" ") }] : [];
    }

    // $`…`, execSync("…") and ["bash", "-c", "…"]: the literal is a shell text.
    const isShellText = before === "$" || before.endsWith(".$") || /(?:exec|spawn|run)\w*$/i.test(caller) || (before === "," && /^-[a-z]*c$/.test(tokens[i - 2]?.text ?? ""));
    return isShellText ? inShell(token.text, file, token.line) : [];
  });
}

/** How `text`, the content of `file`, builds Rust with cargo. */
export function cargoBuildsIn(file: string, text: string): CargoBuild[] {
  if (/\.ya?ml$/.test(file)) return inYaml(text, file);
  if (file.endsWith("package.json")) return inPackageJson(text, file);
  if (/\.m?[jt]s$/.test(file)) return inTypeScript(text, file);
  return inShell(text, file, 1);
}

/** What the guard reads of the tracked files. */
function isRead(file: string): boolean {
  if (/(^|\/)(tests?|specs?|fixtures?|__tests__)\//.test(file) || /\.(test|spec|cy)\./.test(file)) return false;
  if (file.startsWith(".github/")) return /\.ya?ml$/.test(file);
  if (/^[^./]+$/.test(file)) return true; // a root script: dev, release, test
  return /(\.sh|\.m?[jt]s|(^|\/)package\.json|(^|\/)Dockerfile[^/]*)$/.test(file);
}

/** How the repository at `root` builds its Rust: the files the guard read, and every cargo build in them. */
export function cargoBuildsOf(root: string): { files: string[]; builds: CargoBuild[] } {
  const files = git(["ls-files"], root)
    .split("\n")
    .filter((file) => file && isRead(file) && existsSync(join(root, file)));
  return { files, builds: files.flatMap((file) => cargoBuildsIn(file, readFileSync(join(root, file), "utf8"))) };
}

if (import.meta.main) {
  const { builds } = cargoBuildsOf(process.argv[2] ?? process.cwd());
  for (const build of builds) console.log(`${build.file}:${build.line}: ${build.command}`);
  if (builds.length > 0) process.exit(1);
}
