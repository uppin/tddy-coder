import { describe, expect, test } from "bun:test";
import { join } from "node:path";
import { cargoBuildsIn, cargoBuildsOf } from "./cargo-free";

/**
 * The guard that keeps cargo from building this repository's Rust again. It reads how things are
 * built, not the word: the product still builds its users' cargo projects, and Cargo.toml and
 * Cargo.lock are what Bazel resolves the crates from.
 */

const ROOT = join(import.meta.dir, "..");
const commandsIn = (file: string, ...lines: string[]) => cargoBuildsIn(file, lines.join("\n")).map((build) => build.command);

describe("a cargo build is found", () => {
  test("in a workflow step, with its file and line", () => {
    // Given
    const workflow = ["jobs:", "  test:", "    steps:", "      - run: cargo test --workspace --locked"].join("\n");

    // When
    const builds = cargoBuildsIn(".github/workflows/ci.yml", workflow);

    // Then
    expect(builds).toEqual([{ file: ".github/workflows/ci.yml", line: 4, command: "cargo test --workspace --locked" }]);
  });

  test.each([
    ["behind the dev shell", "./dev cargo clippy -p tddy-core", "cargo clippy -p tddy-core"],
    ["behind a variable assignment", "RUST_LOG=debug cargo run -p tddy-coder", "cargo run -p tddy-coder"],
    ["with a toolchain and options before the subcommand", "cargo +nightly --quiet fmt --all", "cargo +nightly --quiet fmt --all"],
    ["after another command", "cd packages && cargo b", "cargo b"],
    ["in a command substitution", 'out="$(cargo build --message-format=json)"', "cargo build --message-format=json"],
    ["through nextest", "cargo nextest run --profile ci", "cargo nextest run --profile ci"],
    ["through a subcommand that builds", "cargo tauri build --bundles app", "cargo tauri build --bundles app"],
    ["inside a shell's -c string", "nix develop --command bash -c 'cargo build --release'", "cargo build --release"],
    ["in a shell's -ec string", 'sh -ec "cargo build"', "cargo build"],
    ["in a condition", "if ! cargo test; then exit 1; fi", "cargo test"],
    ["in a loop's body", "while true; do cargo test; done", "cargo test"],
    ["in a group", "{ cargo build; }", "cargo build"],
    ["behind a command that takes a duration", "timeout -k 5 60 cargo test", "cargo test"],
    ["behind a function of the script", "run_step cargo build", "cargo build"],
    ["by its path", "~/.cargo/bin/cargo build", "~/.cargo/bin/cargo build"],
    ["in quotes", '"cargo" build', "cargo build"],
    ["in a trap", "trap 'cargo clean' EXIT", "cargo clean"],
  ])("%s", (_where, line, command) => {
    expect(commandsIn("release", line)).toEqual([command]);
  });

  test("on the last line of a command that is continued over several", () => {
    // Given
    const script = ["docker run --rm \\", '  -v "$ROOT:/repo" \\', "  cargo build --release"];

    // When
    const builds = cargoBuildsIn("packages/x/docker/build.sh", script.join("\n"));

    // Then
    expect(builds).toEqual([{ file: "packages/x/docker/build.sh", line: 3, command: "cargo build --release" }]);
  });

  test("in a package script", () => {
    expect(commandsIn("package.json", '{ "scripts": { "build": "cargo build -p tddy-desktop && vite build" } }')).toEqual(["cargo build -p tddy-desktop"]);
  });

  test("in a Dockerfile", () => {
    expect(commandsIn("packages/x/docker/Dockerfile", "FROM rust:1", "RUN cd /src && cargo build --release")).toEqual(["cargo build --release"]);
  });

  test("started from TypeScript", () => {
    expect(commandsIn("scripts/x.ts", 'Bun.spawnSync(["cargo", "build", "-p", name]);')).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", 'spawnSync("cargo", ["test", "--workspace"]);')).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", "await $`cargo check --workspace`;")).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", "spawnSync('cargo', ['build']);")).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", 'execSync("cd x && cargo build");')).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", 'spawnSync("bash", ["-c", "cargo build"]);')).toHaveLength(1);
    expect(commandsIn("scripts/x.ts", `const quote = /["']/; spawnSync("cargo", ["build"]);`)).toHaveLength(1);
  });
});

describe("what is not a cargo build", () => {
  test.each([
    ["a shell or YAML comment", "ci.yml", "      # cargo test used to run here"],
    ["a trailing comment", "build", "scripts/bazel-bins.sh  # what cargo build did"],
    ["a TypeScript comment", "scripts/x.ts", "// `cargo build` put them in target/debug"],
    ["a message", "dev", 'echo "run cargo build first" >&2'],
    ["a message in single quotes", "dev", "printf 'cargo test %s\\n' \"$name\""],
    ["a message in TypeScript", "scripts/x.ts", 'throw new Error("cargo build is refused in snapshot mode");'],
    ["reading a manifest", "publish.sh", "grep -m1 '^version' packages/tddy-coder/Cargo.toml"],
    ["hashing the lock file", ".github/workflows/bazel.yml", "key: ${{ hashFiles('Cargo.lock') }}"],
    ["a subcommand that compiles nothing", "scripts/x.sh", "cargo metadata --no-deps --format-version 1"],
    ["a file or variable with cargo in its name", "snapshot-mode", 'cp "$dir/cargo" "$dir/bazel"; build "$CARGO_TARGET_DIR"'],
    ["a list of names", "dev", "for wrapper in cargo bazel bazelisk; do"],
    ["a list of names in TypeScript", "scripts/x.ts", 'const tools = ["bazel", "cargo"];'],
    ["looking for cargo", "dev", "command -v cargo"],
  ])("%s", (_what, file, line) => {
    expect(commandsIn(file, line)).toEqual([]);
  });
});

describe("this repository", () => {
  test("builds no Rust with cargo in a workflow, an action, a script or a package script", () => {
    // When
    const { files, builds } = cargoBuildsOf(ROOT);

    // Then: the guard read what it is meant to guard
    for (const file of [".github/workflows/ci.yml", ".github/actions/bazel-setup/action.yml", "release", "test", "scripts/bazel-bins.sh", "scripts/web-workspace.ts", "packages/tddy-web/package.json"]) {
      expect(files).toContain(file);
    }
    expect(builds).toEqual([]);
  });
});
