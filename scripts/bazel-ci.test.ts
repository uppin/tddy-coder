import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The `Bazel` PR check: a workflow of its own that builds and tests the Bazel targets a PR reaches,
 * plus their dependents, on a macOS runner, through the same acceptance runner developers use. It is
 * not a required check and never holds the snapshot release; cargo stays the build of record.
 *
 * These assertions read the workflows as data (Bun.YAML), so they pin properties, not step text.
 *
 * Plan: docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-pr-checks.md (#bazel-rust-3 11/12)
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown>; env?: Record<string, string> };
type Job = {
  name?: string;
  uses?: string;
  if?: string;
  needs?: string | string[];
  "runs-on"?: string;
  "timeout-minutes"?: number;
  steps?: Step[];
};
type Workflow = {
  name: string;
  on: Record<string, unknown>;
  concurrency?: { group: string; "cancel-in-progress": boolean };
  permissions?: Record<string, string>;
  jobs: Record<string, Job>;
};

const ROOT = join(import.meta.dir, "..");
const WORKFLOWS = join(ROOT, ".github", "workflows");
const workflow = (file: string) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;

const bazel = () => workflow("bazel.yml");
const bazelJob = (): Job => {
  const jobs = Object.values(bazel().jobs).filter((job) => job.name === "Bazel");
  expect(jobs).toHaveLength(1);
  return jobs[0];
};
const steps = (job: Job) => job.steps ?? [];
const stepRunning = (job: Job, pattern: RegExp) => steps(job).find((step) => pattern.test(step.run ?? ""));

describe("the Bazel workflow", () => {
  test("is its own workflow, named Bazel, on pull requests (with ready_for_review) and dispatches", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.name).toBe("Bazel");
    expect(wf.on.pull_request).toEqual({ types: ["opened", "synchronize", "reopened", "ready_for_review"] });
    expect(Object.keys(wf.on)).toContain("workflow_dispatch");
  });

  test("starts with the build gate, so a draft builds only with #forcebuild", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.jobs.gate?.uses).toBe("./.github/workflows/build-gate.yml");
    expect(bazelJob().needs).toBe("gate");
  });

  test("runs only when the gate builds and the change can reach Rust (mode full)", () => {
    // When
    const condition = bazelJob().if ?? "";

    // Then
    expect(condition).toContain("needs.gate.outputs.build == 'true'");
    expect(condition).toContain("needs.gate.outputs.mode == 'full'");
  });

  test("runs on GitHub's Ubuntu 24.04 x86_64 runner, pinned rather than ubuntu-latest, with a bounded timeout", () => {
    // When
    const job = bazelJob();

    // Then
    expect(job["runs-on"]).toBe("ubuntu-24.04");
    expect(job["timeout-minutes"]).toBeGreaterThan(0);
  });

  test("installs no C toolchain: Bazel brings its own clang and libclang (#1369)", () => {
    // When
    const run = steps(bazelJob()).map((step) => step.run ?? "").join("\n");

    // Then
    expect(run).not.toContain("apt.llvm.org");
    expect(run).not.toMatch(/\bclang\b|libclang/);
  });

  test("installs only what Bazel does not deliver, before Bazel runs", () => {
    // Given
    const all = steps(bazelJob());
    const install = all.findIndex((step) => /apt-get install/.test(step.run ?? ""));
    const query = all.findIndex((step) => /bazel.*query/.test(step.run ?? ""));

    // Then
    expect(install).toBeGreaterThanOrEqual(0);
    expect(install).toBeLessThan(query);
    const words = (all[install].run ?? "").split(/\s+/);
    expect(words).toContain("pkg-config");
    // #1369's sysroot delivers these; webrtc-sys runs with no host pkg-config, so it never finds libva
    for (const pkg of ["libglib2.0-dev", "libpipewire-0.3-dev", "libspa-0.2-dev", "libwayland-dev", "libdrm-dev", "libegl-dev", "libgbm-dev", "libxcb1-dev", "libva-dev", "libfontconfig-dev"]) {
      expect(words).not.toContain(pkg);
    }
  });

  test("installs no WebKitGTK or GTK stack: under Bazel tddy-desktop is macOS-only (#1348)", () => {
    // When
    const words = (stepRunning(bazelJob(), /apt-get install/)?.run ?? "").split(/\s+/);

    // Then
    for (const pkg of ["libwebkit2gtk-4.1-dev", "libjavascriptcoregtk-4.1-dev", "libsoup-3.0-dev", "libgtk-3-dev", "glib-networking", "librsvg2-dev", "libayatana-appindicator3-dev", "libcairo2-dev", "libpango1.0-dev", "libgdk-pixbuf-2.0-dev", "libatk1.0-dev"]) {
      expect(words).not.toContain(pkg);
    }
  });

  test("installs zsh, the login shell tddy-agent-launch's Coder back-channel test starts", () => {
    // When
    const run = stepRunning(bazelJob(), /apt-get install/)?.run ?? "";

    // Then: target_back_channel_shell_acceptance runs a report from a zsh login shell; the runner image has none
    expect(run.split(/\s+/)).toContain("zsh");
  });

  test("reclaims runner disk before the build, as the cargo jobs do", () => {
    // Given
    const all = steps(bazelJob());
    const reclaim = all.findIndex((step) => /rm -rf \/usr\/share\/dotnet/.test(step.run ?? ""));
    const build = all.findIndex((step) => /bazel-acceptance\.sh/.test(step.run ?? ""));

    // Then
    expect(reclaim).toBeGreaterThanOrEqual(0);
    expect(reclaim).toBeLessThan(build);
  });

  test("checks out the full history, which the cumulative diff from origin/master needs", () => {
    // When
    const checkout = steps(bazelJob()).find((step) => (step.uses ?? "").startsWith("actions/checkout"));

    // Then
    expect(checkout?.with?.["fetch-depth"]).toBe(0);
  });

  test("turns on the ci Bazel config through the untracked user.bazelrc", () => {
    // When
    const step = stepRunning(bazelJob(), /user\.bazelrc/);

    // Then
    expect(step?.run).toContain("--config=ci");
  });

  test("selects with bazel-affected from the workspace query, then runs the acceptance runner on that list", () => {
    // Given
    const job = bazelJob();

    // When
    const all = steps(job);
    const query = all.findIndex((step) => /bazel\b.*query\b.*--output=streamed_jsonproto/.test(step.run ?? ""));
    const select = all.findIndex((step) => /bun scripts\/bazel-affected\.ts/.test(step.run ?? ""));
    const run = all.findIndex((step) => /scripts\/bazel-acceptance\.sh/.test(step.run ?? ""));

    // Then
    expect(query).toBeGreaterThanOrEqual(0);
    expect(select).toBeGreaterThan(query);
    expect(run).toBeGreaterThan(select);
    expect(all[run].if ?? "").toContain("!= 'none'");
  });

  test("a dispatch selects every target", () => {
    // When
    const select = stepRunning(bazelJob(), /bun scripts\/bazel-affected\.ts/);

    // Then
    expect(select?.run).toContain("--all");
    expect(select?.run).toContain("--master origin/master");
  });

  test("keeps one run per PR, cancelling the superseded one (master pushes queue instead)", () => {
    // When
    const { concurrency } = bazel();

    // Then
    expect(concurrency?.group).toContain("github.head_ref || github.ref_name");
    expect(concurrency?.["cancel-in-progress"]).toBe("${{ github.event_name != 'push' }}");
  });

  test("asks for no more than read access", () => {
    // When
    const { permissions } = bazel();

    // Then
    expect(permissions).toEqual({ contents: "read", "pull-requests": "read" });
  });

  test("pull requests and dispatches only restore; nothing but a master push saves", () => {
    // When
    const saves = steps(bazelJob()).filter((step) => (step.uses ?? "").startsWith("actions/cache/save"));

    // Then
    expect(saves.length).toBeGreaterThan(0);
    for (const save of saves) {
      expect(save.if ?? "").toContain("github.event_name == 'push'");
      expect(save.if ?? "").toContain("refs/heads/master");
    }
  });
});

describe("around the Bazel workflow", () => {
  test("the snapshot release does not wait on it", () => {
    // When
    const trigger = workflow("snapshot.yml").on.workflow_run as { workflows: string[] };

    // Then
    expect(trigger.workflows).not.toContain("Bazel");
  });

  test("#forcebuild dispatches it beside CI and the VM tests", () => {
    // When
    const runs = Object.values(workflow("forcebuild.yml").jobs).flatMap((job) => steps(job).map((step) => step.run ?? ""));

    // Then
    expect(runs.some((run) => run.includes("gh workflow run bazel.yml"))).toBe(true);
  });

  test("CI's script tests run both Bazel check tests", () => {
    // When
    const scriptTests = steps(workflow("ci.yml").jobs["generated-code"]).find((step) => step.name === "CI script tests");

    // Then
    expect(scriptTests?.run).toContain("./scripts/bazel-affected.test.ts");
    expect(scriptTests?.run).toContain("./scripts/bazel-ci.test.ts");
  });

  test(".bazelrc carries a ci config with download retries", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then
    expect(bazelrc).toMatch(/^common:ci --experimental_repository_downloader_retries=\d+$/m);
  });

  test("the cxx runtime webrtc-sys's Linux build script compiles is the cxx version in Cargo.lock", () => {
    // Given
    const lock = readFileSync(join(ROOT, "Cargo.lock"), "utf8");
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const locked = lock.match(/^name = "cxx"\nversion = "([^"]+)"$/m)?.[1];

    // When
    const pinned = [...module.matchAll(/@crates__cxx-([0-9][^/]*)\/\//g)].map((match) => match[1]);

    // Then
    expect(locked).toBeDefined();
    expect(pinned.length).toBeGreaterThan(0);
    for (const version of pinned) expect(version).toBe(locked);
  });

  test("webrtc-sys's DEP_CXXBRIDGE1_HEADER is the bare execpath, which rules_rust already makes absolute", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");

    // When
    const value = module.match(/"DEP_CXXBRIDGE1_HEADER": "([^"]+)"/)?.[1];

    // Then: a `$${pwd}/` prefix doubles the execroot ("<execroot>//<execroot>/external/...")
    expect(value).toMatch(/^\$\(execpath @crates__cxx-[^/]+\/\/:include\/cxx\.h\)$/);
  });

  test("every patch a crate annotation applies is a file in //bazel that //bazel exports", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const build = readFileSync(join(ROOT, "bazel", "BUILD.bazel"), "utf8");

    // When
    const patches = [...module.matchAll(/"@@\/\/bazel:([^"]+\.patch)"/g)].map((match) => match[1]);

    // Then: webrtc-sys's OUT_DIR links and Linux C++ driver mode, then #1369's hermetic-sysroot set
    expect(patches).toEqual([
      "webrtc-sys-out-dir.patch",
      "webrtc-sys-linux-cxx-driver.patch",
      "khronos-api-relative-paths.patch",
      "khronos-egl-no-pkg-config.patch",
      "wayland-sys-no-pkg-config.patch",
      "libspa-sys-manifest-dir.patch",
      "yeslogic-fontconfig-sys-no-pkg-config.patch",
    ]);
    for (const patch of patches) {
      expect(existsSync(join(ROOT, "bazel", patch))).toBe(true);
      expect(build).toContain(`"${patch}"`);
    }
  });

  test("every bindgen build script runs with include-path detection off, so no host clang's headers leak in", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const annotations = module.split(/^crate\.annotation\(/m).slice(1);

    // When
    const bindgen = annotations.filter((block) => block.includes('"BINDGEN_EXTRA_CLANG_ARGS"'));

    // Then: the ubuntu-24.04 runner's /usr/bin/clang put its builtin headers behind libclang 11's
    // (`unknown type name 'intmax_t'`); a CLANG_PATH that is not an executable falls through to PATH
    expect(bindgen.map((block) => block.match(/crate = "([^"]+)"/)?.[1])).toEqual(["libspa-sys", "pipewire-sys"]);
    for (const block of bindgen) expect(block).toContain('"CLANG_PATH": "/bin/false"');
  });

  test("the ci config skips Linux-incompatible targets the selection names explicitly (tddy-desktop, #1348)", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then: the selection lists labels from `bazel query`, which does not evaluate target_compatible_with
    expect(bazelrc).toMatch(/^build:ci --skip_incompatible_explicit_targets$/m);
  });

  test("the ci config turns the disk cache off, so the runner holds one copy of every output", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then: with the host disk cache on, the full selection filled the runner's 108 GB at action 12,172
    // of 12,751; developer hosts keep their shared cache
    expect(bazelrc).toMatch(/^common:ci --disk_cache=$/m);
    expect(bazelrc).toMatch(/^common --disk_cache=~\/\.cache\/bazel-disk-cache$/m);
  });

  test(".bazelrc names no host C compiler, so the C toolchain is the one Bazel delivers", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then
    expect(bazelrc).not.toMatch(/--repo_env=CC=/);
  });
});
