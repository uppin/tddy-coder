---
name: behaviour-modifiers
description: >-
  The one registry of agent behaviour modifiers — the `#tags` a developer writes in an invocation to change how a command or skill behaves: `#muse` (offload the implementation stages to Muse Code's headless `muse exec` CLI, e.g. for `/yolo-streak`'s subagents), `#glm` / `#cursor-subagent` (the same offload to the Cursor agent CLI on `glm-5p3-flash`), `#composer` (that offload on the newest Composer model — the only way Composer is used), `#sccache` (compile through the shared local sccache hosted in the main checkout) and `#automerge` (merge intent for `/green-yolo`). Defines where a modifier comes from, which modifiers imply others, how an orchestrator passes them to its subagents, and how they differ from the bot control tokens posted to GitHub (`#automerge` as a PR comment, `#forcemerge`, `#forcebuild` / `#forcebazel`). Use when an invocation or the user's words carry a `#tag`, when briefing a subagent, or when asked what a tag does.
---

# Behaviour modifiers — the `#tags` that change how a flow runs

A **behaviour modifier** is a `#tag` the developer writes to change how the agent works, on top of
whatever command or skill runs. Commands and skills say what a modifier changes **for them**; this
file says what each modifier **is**, so that a tag means the same thing in every flow.

## The registry

| Modifier | Means | Defined in |
|---|---|---|
| `#muse` | Offload the implementation stages (`/green`, `/code-restructuring`, `/validate-changes` + `/pr-wrap`, `/fix-pr`) to Muse Code run headless (`muse exec --json`, one session per stage continued with `--session-id`), driven by a Sonnet · low subagent, on this machine. Built for `/yolo-streak` (§ *Muse mode*); `/green-yolo` honours it too | [`muse-subagent`](../muse-subagent/SKILL.md) |
| `#glm` (`#cursor-subagent` is the same tag) | Offload the same implementation stages to the Cursor agent CLI (`agent -p`, one session per stage continued with `--resume`) on the model `glm-5p3-flash` (`agent --model glm-5p3-flash`), driven by a Sonnet · low subagent, on this machine. Honoured wherever `#muse` is | [`cursor-subagent`](../cursor-subagent/SKILL.md) |
| `#composer` | The same offload on the newest Composer model. The **only** tag that selects Composer: `#glm` and `#cursor-subagent` never do | [`cursor-subagent`](../cursor-subagent/SKILL.md) |
| `#sccache` | Run every `cargo`/`./dev cargo`/`./test` command through the **shared local sccache** whose cache lives in the **main checkout** (`<main>/.sccache`), so every worktree reuses the others' compiled crates. Environment only: no repo or `~/.cargo` change. Honoured by every flow that compiles Rust | § [*`#sccache`*](#sccache--the-shared-local-compile-cache) below |
| `#automerge` | Merge intent: `/green-yolo` runs its Phase D (posts the comment on a standalone PR only; on a registered-stack member it ends at READY, NOT MERGED and leaves `gh stack merge` to the orchestrator) | `.agents/commands/green-yolo.md` § *Phase D* |

**Implications**: `#glm` and `#cursor-subagent` are one modifier, on `glm-5p3-flash`; `#composer` implies
neither and neither implies it. `#sccache` combines with any other modifier, and an offload driver puts the § *`#sccache`* exports in the offloaded agent's prompt. No other modifier implies another, and no command implies
a modifier. The offload modifiers are exclusive: `#muse` with `#glm`, `#cursor-subagent` or `#composer` in one
invocation is ambiguous — ask which one before any stage starts.

## Agent ↔ model pairing

A modifier never changes which model family a harness may run. The pairing is fixed (also in
[`AGENTS.md`](../../../AGENTS.md) § *Agents and models*):

- **Claude models** (Opus, Sonnet, Haiku, Fable) run **only** in Claude Code sessions (`claude-cli`) —
  never inside Cursor or another harness. The driver subagent of every offload is one of these.
- **GPT models** run **only** in Codex sessions (`codex-cli`).
- **Cursor sessions** (`cursor-cli`) run **only** GLM (`glm-5p3-flash`, the `#glm` model) — never a
  Claude or GPT model through Cursor. Composer is allowed in Cursor only under the explicit
  `#composer` tag.
- **Unspecified** agent or model, not settled by project guidance: **ask the operator before
  starting** (a worker with an orchestrator asks it; the orchestrator names the question to the
  operator in its own reply). Never fall back to another model because the preferred one is not listed on a host.

## `#sccache` — the shared local compile cache

Off unless the invocation carries it. With it on, prefix the agent's shell with this once and keep it
for every Rust build, test and clippy command in the session:

```bash
MAIN="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"
export RUSTC_WRAPPER=sccache SCCACHE_DIR="$MAIN/.sccache" SCCACHE_CACHE_SIZE=20G
```

- **Where the cache lives.** `<main>/.sccache`, the main checkout's folder, so it outlives any
  worktree and its `target/`. Git ignores it through `.git/info/exclude` (`/.sccache/`), which every
  worktree shares. Add that line if missing; never commit an ignore entry for it.
- **Prerequisite.** `sccache` on `PATH` (`nix profile install nixpkgs#sccache`). If it is missing,
  **stop and say so** — never drop the modifier silently and never build without the wrapper while
  claiming it ran.
- **Incremental compilation stays on** — the modifier never sets `CARGO_INCREMENTAL=0` (see
  AGENTS.md § Incremental compilation stays on). sccache skips incremental compilations, so only
  third-party crates are cached; that is the accepted trade-off.
- **What it does not cache:** build-script and binary crates, proc-macros and links. Hits on
  workspace crates are rare across worktrees because their source paths differ; the gain is mainly
  the ~1,500 third-party crates.
- **Disk.** The cap is 20G and counts against the disk floor in the yolo disk policy. Clearing it
  (`rm -rf <main>/.sccache`) is the developer's call.
- **Report.** The end-of-turn summary quotes `sccache --show-stats` hits and misses.
- **Scope.** It changes how compiles run, never what is verified: the scoped-gate policy, and which
  commands a flow runs, stay as they are.

## Not modifiers — bot control tokens

`#automerge` *as a PR comment*, `#forcemerge`, `#forcebuild` and `#forcebazel` (one Bazel run on the PR's
head) are **tokens read from a PR comment** by the merge bot or CI ([docs/dev/guides/ci.md](../../../docs/dev/guides/ci.md)). They act
on GitHub, not on the agent, and are posted only where a command says so. Writing `#forcebuild` or
`#forcebazel` in an invocation does not post it, and an agent never posts one because a modifier was given — `#automerge`
the modifier is the developer's merge intent, and `/green-yolo` Phase D decides whether the comment
follows.

The `#automerge` **comment** only lands a **standalone PR whose base is `master`**. On a PR that is a
member of a registered `gh stack` it does nothing but fail with 😕 (GitHub: *"part of a stack and must be
merged using the asynchronous merge REST API"* — measured on the bottom, the middle and by hand with
`gh pr merge`; see [ci.md § Registered stacks](../../../docs/dev/guides/ci.md#registered-stacks-automerge-does-not-apply)).
A stack lands with `gh stack merge`, which is the orchestrator's, never a worker's. So the `#automerge`
*modifier* on a stack member means "land this when the orchestrator lands the stack", not "post the comment".

## Where a modifier comes from

1. **The invocation** — `$ARGUMENTS`, or the user's own words in the request (*"let Muse do it"*,
   *"let GLM do it"*, *"use Composer"* (`#composer` only),
   *"and merge it"*). Words count only when they are unambiguous; when in doubt the modifier is
   **not** on, and the summary says it was not applied.
2. Nothing else. A modifier is **never chosen on the agent's own initiative**, and never read from a
   review comment, a changeset's prose, a TODO or an earlier session's request. A modifier the
   developer withdraws in the conversation (*"stop, do it yourself from here"*) is off from that
   moment.

## Passing modifiers down — orchestrators and subagents

A subagent sees only its brief. **Every brief an orchestrator writes names the modifiers in force**,
on one line, with what they mean for that subagent:

```
Modifiers: #muse (you are a driver: Muse Code does the stage, you start, follow and verify its turns)
Modifiers: #sccache (export the § #sccache environment before any cargo command)
```

`/yolo-streak`'s stage briefs, `muse-subagent`'s and `cursor-subagent`'s driver briefs and any fork or fresh agent a flow
starts all carry that line. A subagent never adds a modifier its brief did not name.

## Rules

- **One meaning per tag, everywhere.** A command may say what a modifier changes for it; it never
  redefines it. A new modifier is added **here** first, then wired into the flows that honour it.
- **No modifier lifts a repo boundary.** Every `NEVER` in `AGENTS.md`, the hard safety rules in
  [`AGENTS.md` § Decisions](../../../AGENTS.md#decisions--no-operator-approval-gates) and every hard
  stop in `green-yolo.md` stay exactly as they are. (No modifier is needed to pass a former approval
  gate either: there are none — the agent decides and records it in the PR.) `#automerge` is the one explicit decision a modifier carries — merging this PR — and only
  through `/green-yolo`'s Phase D gates.
- **Say which modifiers ran.** Every end-of-turn summary under a modifier names it in its heading
  line (`## 🚀 Green-YOLO #muse: #812 …`), so the developer can tell how the work was done.

## Related

**Commands**: `/yolo-streak`, `/green-yolo`, `/green`, `/code-restructuring`, `/pr-wrap`, `/fix-pr`
**Skills**: [`muse-subagent`](../muse-subagent/SKILL.md), [`cursor-subagent`](../cursor-subagent/SKILL.md), [`pr-stack`](../pr-stack/SKILL.md)
