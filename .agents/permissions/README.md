# Agent permission rules, repo-bound

This directory carries the permission rules the house CLIs should run with,
checked in next to the code they govern instead of hidden in home directories.
Nothing here auto-applies: each harness picks its rules up as described below.

## Files

- `antigravity.json` — allow/deny rules in Antigravity `settings.json` shape
  (`permissions.allow` / `permissions.deny` of `command(...)` prefixes).
  Inject for a session with:
  `agy --settings .agents/permissions/antigravity.json`
- This README — what each harness honours, what was probed, and the limits.

## What Antigravity honours

- Home config `~/.gemini/antigravity-cli/settings.json` is authoritative
  (confirmed in the binary's own docs: "The CLI is configured via ...").
- No project-level permission file was found. Probed and ignored:
  `<project>/.gemini/settings.json` and
  `<project>/.gemini/antigravity-cli/settings.json`, each with a deny rule,
  in untrusted and trusted trees (the command ran anyway).
  The binary documents project overrides for file/internet/sandbox/auto-exec
  policies and "project-scoped permission grants", but no discoverable file
  path carries them; the live orchestrator session runs on home config only.
- `--settings` injection of these exact keys is verified working: a session
  started with the deny list refused `cat .env` citing the matching rule,
  and ran an allowed `git status` unprompted.
- Launch wiring (not yet done — needs a code change, not YAML): tddy builds
  every antigravity-cli `--settings` file at launch from the slot inputs
  (`tddy-coding-agent-specs` `render_settings_permissions_json`: orchestrator
  allow/deny lists only; the YAML `settings_permissions` slot declares just
  flag + filename). There is no YAML knob to substitute this repo file.
  Wiring it in means teaching the renderer to read
  `<workdir>/.agents/permissions/antigravity.json` and merge its allow/deny
  with the slot inputs (plus tests proving the merge). Note the merge alone
  changes nothing while callers pass the fail-closed `deny: [command(*)]`:
  deny wins, so every command still prompts until the orchestrator relaxes
  its default inputs for sessions that opt into these rules.

## What Muse Code honours

- No project-level permission file support found. `muse exec` in a scratch
  workspace with `.muse/settings.json` containing an unknown key prints no
  unknown-key warning, trusted or not — the file is not read.
- Global `~/.config/muse/settings.json` only selects
  `permissions.default_profile` (here `:unrestricted`); prompts are driven by
  the launch approval mode (`on-request` default), not by file rules, and no
  local schema documents authorable per-command rules. So this directory
  ships no Muse rules file: there is nothing for it to be read by.
- Launch wiring: the repo spec (`packages/tddy-coding-agent-specs/specs/muse.yaml`)
  cannot pass a policy — its slots are `unsupported` and its argv is fixed,
  so there is no flag slot to add a narrow policy to. Probed against a real
  `muse` binary: `--approval-mode` (untrusted|on-request|never) and
  `--permission-profile <ID>` both exist, but the mode is global (never is a
  blanket allow-all, forbidden) and named profiles must be defined somewhere
  no local schema documents — profile objects need `approval` plus three
  more dimensions (`network` and `filesystem` structs probed; per-command
  rules do not appear in the profile shape at all). What it would take:
  spec argv/slot support for the two flags, plus a documented profile
  definition supporting per-command narrowing that does not exist today.
  Until then: no Muse launch change; leave prompts driven by launch mode.

## Rule design (both lists)

- Allows are provably safe prefixes observed repeating in recent session
  logs: read-only git, gh reads, the two repo scripts, `tddy-tools`,
  `./dev bun`, status commands, `bazel|bazelisk test/build/query`.
  Bare `bazel` is excluded (`bazel run` executes anything); cargo in any
  form is excluded (hosts build/test with Bazel; CI runs cargo), including
  `./test` and `./dev cargo`.
- Denies assume deny-wins-over-allow, the standard precedence. The trailing
  space in `git push --force ` keeps `--force-with-lease` (the only
  permitted force push, always leased) matching the allow side.
- `--no-verify` is not expressible as a `command(...)` prefix
  (the flag sits mid-command), so it is covered by never allowing
  `git commit`/`git push` at all: both always prompt.
- File readers (`cat`, `grep`, `sed`, `head`, `tail`) stay unallowed on
  purpose: an allow on them would hollow out the `.env` denies.
- `gh api`, `gh auth`, `gh secret`, `git reset`, `git rm`, `python3`,
  `timeout`, and `rm` stay unallowed: reads that can write, secrets-adjacent,
  destructive, or arbitrary-code carriers keep prompting.
