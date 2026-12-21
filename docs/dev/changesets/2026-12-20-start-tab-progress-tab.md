# 2026-12-20 — Opening a starting session shows its Progress tab (#start-tab 5/8)

**Type:** Feature · **Packages:** `tddy-client-web`, `tddy-session-create-web`, `tddy-session-web`, `tddy-workspace-web`, `tddy-storybook`
**PR:** [#1279](https://github.com/uppin/tddy-coder/pull/1279)

Opening a starting session — from its row — shows a Progress tab with the start's steps and live
log lines, Cancel, the passphrase prompt and a failed start's error; when the start succeeds the
view hands over to the session on its Agent tab. Detail:
[packages/tddy-session-web/docs/changesets/2026-12-20-start-progress-tab.md](../../../packages/tddy-session-web/docs/changesets/2026-12-20-start-progress-tab.md);
behaviour: [docs/ft/web/session-terminal-tabs.md](../../ft/web/session-terminal-tabs.md)
§ A starting session's Progress tab and
[docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md) § A start's Progress tab.

Validation at wrap ([W], 2026-12-21): the stack gate found `HEAD` already on the base tip
`2507f0378` (no rebase; the six commits above it are this PR's only), no `TODO(progress-tab)`
stub remained, and the local unit suites passed as listed in the package entry. As shipped, the
view renders its steps and lines itself (same test ids) rather than reusing
`CreateSessionStartProgress` / `TaskLogLines`, and the no-longer-known state carries no back
link — both covered by the acceptance spec as shipped.

Backlog: no `docs/dev/todo/` entry is deleted by this wrap. The changeset's prerequisite
`2026-08-01-session-attach-ui-follow-ups.md` (ℹ ANSWERED for this node: the tab reads
`WatchTask` on the owning host's own client, so forwarding is not needed) stays open for its own
owners; the recommendation recorded at wrap is to keep it — its remaining items are not this
node's to close.

Code issues: `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md`
is re-measured 600 → 620 and stays open for the post-stack sweep — n6 (#1283), n7 (#1280) and
n8 (#1281) also touch that file, so its split is deferred rather than landed here.
`oversized-file-session-main-pane.md` is untouched by this PR and left alone.
