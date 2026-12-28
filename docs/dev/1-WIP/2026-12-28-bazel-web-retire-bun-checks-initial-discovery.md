# Initial discovery: retire-bun-checks (`#bazel-web` 7/7)

**Date:** 2026-12-28
**Read at:** master 4407bfacf
**Method:** reading, and a throwaway Bazel workspace outside the repository that built the real packages

## Conclusions

- The 17 library packages form an acyclic graph. `tddy-web` (the app) and `tddy-storybook` are the only wiring packages.
- Aspect's rules carry a linked package's types and its code separately, and a type check receives only the types. "Depend on declarations only" therefore needs no trick: it is what the build graph does.
- A package's `package.json` names `.ts` files as its entry points. TypeScript does not fall back from `x.ts` to `x.d.ts`, so Bazel's copy of the file needs a `types` entry for each export. The checked-in file stays as it is.
- In the prototype, 12 of 16 packages type-checked from declarations with no code change, in 62 s from an empty cache. Two have a gap of their own (see *Exploration 2*); two more only depend on those.
- All 15 unit suites started under a pinned bun in 10 s. What failed was undeclared input: the package's own `bunfig.toml`, `scripts/web-package-boundary.ts`, `scripts/real-git.ts`, builders in `src/test-utils`.
- Everything was fetched through the private npm registry, with the public one blocked.
- Aspect's rules report usage to the vendor by default. `common --repo_env=DO_NOT_TRACK=1` turns that off. We do not commit `MODULE.bazel.lock`, so without the line even the first run would report. The module is not in our graph today.
- `rules_js` refuses to resolve until the packages allowed to run install scripts are listed. The list is empty: no npm package runs code at install time.

## Exploration 1 — packages and their tests

| Package | Uses | Sources | Unit files | Component specs |
|---|---|---|---|---|
| ui-web | – | 19 | 4 | 3 |
| react-commons | – | 39 | 29 | 0 |
| rpc-web | – | 8 | 1 | 0 |
| connectrpc-testkit | – | 2 | 0 | 0 |
| client-web | react-commons | 124 | 30 | 1 |
| tauri-web | rpc | 10 | 4 | 0 |
| livekit-rpc-web | rpc | 15 | 5 | 2 |
| livekit-web | client, livekit-rpc, ui | 57 | 18 | 3 |
| terminal-web | client, tauri, ui | 108 | 29 | 27 |
| rpc-playground-web | client, ui | 11 | 4 | 2 |
| session-create-web | client, ui | 110 | 18 | 45 (+3 e2e) |
| chat-web | client, commons, rpc, ui | 36 | 9 | 13 |
| hosts-web | client, terminal, ui | 41 | 7 | 25 |
| workspace-web | chat, client, ui | 85 | 11 | 45 |
| workqueue-web | chat, client, commons, session-create, ui, workspace | 86 | 24 | 26 |
| session-web | chat, client, hosts, commons, rpc, session-create, terminal, ui, workqueue, workspace | 244 | 50 | 172 |
| storybook (wiring) | all | 28 | 2 | 0 |
| web (wiring) | all | 68 | 14 | 60 (+16 e2e, 1 Playwright) |
| rust-typescript-tests | generated code | – | 1 | 0 |

- `main`, `types` and `exports` all name raw `./src/*.ts(x)`; nothing is compiled before use.
- Imports that leave a package: `scripts/web-package-boundary.ts` (12 `packageBoundary.test.ts`), `scripts/real-git.ts` (2 tests), `scripts/vite-prebundle.ts` (every `vite.config.ts`), and one session-web spec that uses two drivers of terminal-web.
- Six packages have a `bunfig.toml` of their own; the root one preloads `scripts/test-each.ts` and a file of session-web.
- `package.json` › `tddyCi.needs`: livekit-rpc-web needs `echo_server` and LiveKit, rust-typescript-tests needs the bundle and `tddy-coder`, web needs the bundle.

## Exploration 2 — the prototype

- rules: `aspect_rules_js` 3.6.1, `aspect_rules_ts` 3.10.1, TypeScript 5.9.3, bun 1.3.11 from its GitHub release.
- `pnpm-lock.yaml` came from `bun.lock`: bun writes a yarn lock, `pnpm import` reads it (21 s). 1,208 packages against bun's 1,221; the difference is duplicates bun keeps and floating `latest` types. The private registry's address lands in the file as `tarball:` entries, so the generator strips them.
- `livekit-web`: `import.meta.env` has no type once Vite's types are not pulled in by accident.
- `terminal-web`: `src/engine/terminalEngineAttachContract.ts` is a Cypress suite in the production sources.
- No second copy of React appeared.
- 959 MB of `node_modules` unpacked; extracting them is cheap, so it is a question for the first PR's measurement whether the cache should hold them.

## Exploration 3 — how the repository runs Bazel today

- `.bazelrc` puts `//bazel/test_runner` before every test. It passes a program without `TDDY_PROCESS_PER_TEST=1` through unchanged.
- `scripts/bazel-changed.ts` runs every affected test except `external` ones. Web tests would land on the Rust shards unless they are kept out.
- `packages/tddy-web:dist` is a filegroup over a bundle bun built earlier; the production desktop app embeds it and cannot be built without it.
- `release-e2e.yml` builds that bundle in the job `web-bundle` and hands it on as an artifact.
- `web.yml` and `storybook.yml` are switched off since 2026-12-27.

## Exploration 4 — npm packages with an install script

Read from an install of today's `bun.lock` with scripts switched off (Linux); macOS adds only `fsevents`, which has none. Eight versions of seven packages have one:

| Package | What its script does | Who uses it | How it is covered |
|---|---|---|---|
| cypress 14.5.4 | downloads the Cypress program | every component spec | a Bazel download with a checksum per platform (component-tests) |
| esbuild 0.25.12, 0.28.2 | puts the platform's program in place of a launcher | Vite, Storybook | not needed: both versions ran without it, from the platform package in the lock; app-bundle proves it inside Bazel |
| @bufbuild/buf 1.66.1 | the same | generated protocol code | not needed: it ran without it; that check stays on `bun install` |
| tesseract.js 5.1.1 | prints a donation request | tddy-web | not needed |
| msw 2.12.14 | copies a worker file when `package.json` names a folder | another package pulls it in | not needed: no package names a folder |
| geckodriver 6.1.1, edgedriver 6.3.0 | download a browser driver | the desktop app's WebdriverIO | not used by a Bazel target; that suite stays on `bun install` |

## Exploration 5 — backlog

| Entry | Verdict |
|---|---|
| 2026-11-07-web-checks-ignore-the-rust-binaries-they-exec | resolved by rust-backed-tests |
| 2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle | resolved by app-bundle |
| 2026-11-07-rust-typescript-tests-does-not-typecheck | resolved by rust-backed-tests |
| 2026-10-18-web-tests-start-livekit-from-the-floating-master-image | resolved by rust-backed-tests |
| 2026-10-18-livekit-web-start-echo-server-intermittently-exceeds-its-task-timeout | during: rust-backed-tests |
| 2026-11-07-{terminal-web,session-web-specs,session-create-web-specs,workspace-web-specs,tddy-web}-…-typecheck | during: library-packages keeps today's exclusions |
| 2026-12-04-cypress-configs-not-typechecked | during: component-tests |
| 2026-10-23-cypress-runs-without-the-react-compiler | unchanged: component-tests |
| 2026-11-07-create-session-cypress-support-duplicates-tddy-web | unrelated, seen |
| 2026-11-07-tddy-client-web-holds-ui-and-terminal-helpers | unrelated, seen |

Code issues in the path (large files in session-create-web, session-web, tddy-web, workspace-web): none is touched; no file grows.
