# Agent permission rules, repo-bound

This directory carries the permission rules the house CLIs should run with,
checked in next to the code they govern instead of hidden in home directories.
Nothing here auto-applies: each harness picks its rules up as described below.

## Files

- `antigravity.json` — allow/deny rules in Antigravity `settings.json` shape
  (`permissions.allow` / `permissions.deny` of `command(...)` prefixes).
  Inject for a session with:
  `agy --settings .agents/permissions/antigravity.json`
- `repo-policy.sh` + `muse-hooks.json` — the same policy as a Claude-style
  PreToolUse hook for Muse: deny tiers exit 2 with a reason, the
  allow-list prints an `{"decision":"approve"}` envelope. Unit-tested via
  stdin pipes (18 cases: 8 denies, 5 allows, 5 neutral fall-throughs).
  Muse sessions the daemon launches pick them up — see the Muse section.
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
  unknown-key warning, trusted or not — the file is not read. `-c` key
  overrides (`-c a=1`, `-c permissions.allow=...`) and `-c <json>` are
  refused outright (`unknown -c/--config`, `Failed to parse -c as JSON`),
  so (a) — pointing Muse at a policy file — does not exist. Named profiles
  (c) need four dimensions and carry no per-command rules (probed), and
  every probe spelling fails closed the same way as an unknown key.
- What Muse DOES honour: Claude-style PreToolUse hooks (b). A
  `{PreToolUse: [{matcher: Bash, hooks: [{type: command,
  command: <path>}]}}]` map delivered as the `-c hooks=` value fires once per Bash
  call with `tool_input.command` on stdin; exit 2 denies with a message on
  stderr (`blocked by ...`, observed end-to-end); exit 0 with an
  `{"decision":"approve"}` envelope is the documented prompt-skip.
  `repo-policy.sh` implements this PR's tiers against that schema
  (deny: `--no-verify`, bare force push, `stack unstack`, rm at/above
  `/ $HOME /home /etc /usr /var` or outside the session worktree, curl/wget
  downloads, readers pointed at `.env`; allow: the same read-only
  prefixes as `antigravity.json`; everything else falls through to the
  normal approval flow), and `muse-hooks.json` is the registration
  manifest (relative hook path as checked in; the launch spec should render
  it absolute per worktree — relative resolution was verified working, but
  against which base directory is unpinned).
- Pickup: `--hooks` does not exist in the installed Muse (1.5.5 refuses it
  on both the TUI and `exec`, as it refuses `--continue`); the earlier
  end-to-end verification above no longer reproduces. No project-level
  auto-load of these hooks was found either — `.muse/settings.json` is
  unread (above), and no other project manifest is documented locally. What
  carries the policy today: the daemon's `muse-config-arg` hooks adapter
  merges this manifest into the one `-c hooks=…` value of every managed
  muse launch whose worktree carries it (a second `-c hooks=` is refused
  as a clashing key, so the merge is the only ride). Sessions started
  outside the daemon still pick nothing up; prompts stay driven by launch
  mode there.
- Assumed, not observed: the approve envelope skipping an interactive
  prompt (headless `exec` never prompts, so only the no-envelope path was
  observable), and deny-wins precedence inside the shared hook protocol.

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
