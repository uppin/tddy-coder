# App Shell — Unified Layout

**Component:** `AppShell` (`packages/tddy-web/src/components/shell/AppShell.tsx`)
**Applies to:** every daemon-mode routed screen

## Overview

All daemon-mode screens render inside a single `AppShell` that owns the top chrome:
a top-left hamburger navigation menu (`DaemonNavMenu`), the screen title, the daemon/host
selector (`DaemonSelectorConnected`), and the user avatar. Screens supply only their body
content. This replaces the previous arrangement where each screen hand-rolled its own header
row, which had let the sessions screen ship without a hamburger menu.

## Why

Before this change, `tddy-web` had no shared shell: routing was a hash switch in
`src/index.tsx` and every screen built its own header. Consequences:

- The sessions drawer screen (`#/sessions`) had **no hamburger menu**, stranding users
  with no way to reach other screens.
- Two "Sessions" entries coexisted — the legacy monolithic `ConnectionScreen` (`#/`) and
  the newer drawer screen — with the legacy one still the default.
- The LiveKit "Connected participants" table was buried inside `ConnectionScreen`.
- The standalone auth/connection forms used inline hardcoded hex colors instead of the
  shared shadcn theme tokens.

## AppShell

`AppShell` accepts:

| Prop | Purpose |
|------|---------|
| `title` | Screen title shown in the header. |
| `onNavigate` | `(path) => void` — wired to the hamburger menu. |
| `variant` | `"scroll"` (default) for content screens; `"fullbleed"` for drawer screens. |
| `headerRight` | Optional extra controls placed left of the selector. |
| `dataTestId` | Forwarded to the shell root (e.g. `sessions-drawer-screen`). |
| `children` | Screen body. |

- **`scroll`** — a padded, vertically scrolling content column (the previous
  `screenShellClassName`). Used by Projects, Hosts, Accounts, VMs, Worktrees, RPC Playground, LiveKit.
- **`fullbleed`** — a full-height (`h-[100dvh]`) flex column with a thin header bar and a
  `flex-1 min-h-0 overflow-hidden` body so a drawer's two-pane layout and its pinned footer
  (e.g. `HostStatsFooter`) both survive. Used by the Sessions and Tasks drawer screens.

The header (hamburger + title + selector + avatar) is defined once, in `AppShell`, so no
screen can render without the navigation menu.

## Navigation menu

`DaemonNavMenu` (top-left hamburger, `data-testid="shell-menu-button"`) lists, in order:

- **Sessions** → `#/sessions` (`shell-menu-sessions`)
- **Worktrees** → `#/worktrees`
- **Tasks** → `#/tasks`
- **Projects** → `#/projects`
- **Hosts** → `#/hosts` (`shell-menu-hosts`) — see [hosts-screen.md](./hosts-screen.md)
- **Accounts** → `#/accounts` (`shell-menu-accounts`) — see [accounts-screen.md](./accounts-screen.md)
- **VMs** → `#/vms`
- **LiveKit** → `#/livekit` (`shell-menu-livekit`)
- **RPC Playground** → `#/rpc-playground`

The former separate "Sessions" (`#/`) and "Sessions (new)" (`#/sessions`) items are
collapsed into the single **Sessions** entry.

## User avatar — expired sign-in indicator *(added 2026-11-30)*

`UserAvatar` (`packages/tddy-workspace-web/src/signin/UserAvatar.tsx`) reads
`githubCredentialProblem` from the auth port: empty while GitHub accepts the signed-in person's
token, GitHub's answer since it stopped (HTTP 401).

- While a problem is recorded the icon carries a red **"!"** badge
  (`user-profile-attention`), and its accessible name says to sign in again.
- A tooltip (`role="alert"`, `github-signin-again-tooltip`) says *Sign in again*, shows
  GitHub's answer, and offers **Sign in again** (`github-signin-again-action`) and a close (×,
  `github-signin-again-dismiss`).
- Closing hides the tooltip but keeps the "!"; the profile menu still shows the problem above
  *Sign out* (`profile-menu-github-problem`). The tooltip returns only for a *different*
  problem text, or on a page reload (dismissal is component state).
- **Sign in again** signs out (the same action as *Sign out*), leading to the sign-in screen; a
  fresh sign-in retains a new token and clears the state. The dashboard learns the state by
  polling `GetAuthStatus` every 60 s while signed in and on window focus — asking never calls
  GitHub. Full requirements: [expired-github-login-indicator.md](./expired-github-login-indicator.md).

**The LiveKit entry is always offered.** It was once removed on a host reached over a wire that
carries no presence, on the reading that the whole screen was participant presence — but only the
roster is. The room list beside it is plain daemon RPC and shows the LiveKit server's own view of
its rooms on every connection the menu can be rendered for, the desktop's own host over IPC
included. Since the screen always leads somewhere, the rule that removed the entry no longer has a
case to answer, and the missing half explains itself on the screen where the operator can see which
half it is. See [capability gating](../../../packages/tddy-web/docs/capability-gating.md).

## Default route

The route switch's catch-all renders `SessionsDrawerScreen`, so **`#/` opens the sessions drawer**;
since 2026-08-01 it is also *canonicalised* to `#/sessions` (a replace, so it costs no history
entry). The legacy `ConnectionScreen` and its `#/terminal/:id` route are removed; deep-linking to a
session uses `#/sessions/:id`. A `#/sessions/<unknown-id>` that resolves to no known session (after
the list loads) shows a "session not found" state with a Home link
(`terminal-route-unknown-session` / `-home`).

## Routing (updated 2026-08-01)

The hash switch described here now covers only the **screen**. Every navigable selection *inside* a
screen — the selected session and task, the create-session pane, the inspector's
tab and open/expanded state, the Code pane, the task output channel, the worktrees project filter,
the RPC-playground selection, and **the selected host** — is likewise carried in the URL, and the
URL is the source of truth for all of it (Back, Forward, an edited address bar and a pasted link all
move the app). `AppShell`'s `onNavigate` is now a thin wrapper over the shared location store.

See **[url-state-routing.md](url-state-routing.md)** for the full grammar, the push/replace rules,
and host precedence.

## LiveKit screen

**Route:** `#/livekit` · **Component:** `LiveKitAppPage`
(`packages/tddy-web/src/components/livekit/`)

Renders the "Connected participants" panel (`data-testid="connected-participants-panel"`)
extracted from the old `ConnectionScreen`: the pure `ParticipantList` fed by the common room's
participants and observed status, with the [rooms panel](livekit-rooms-panel.md) below it.

The route stays reachable on a host that carries no presence — a deep link should not 404 — but the
screen renders a single explanation in place of both panels, naming the connection as the reason
there is no roster and no room list. The panels themselves are not rendered empty or disabled.

The roster reports the room's real state rather than the gate's verdict. "Connecting to presence
room…" means a join is in flight; a failed join shows the reason the join failed, which is what the
operator came here for; "not available on this connection" is said only when nothing is being joined
*and* the wire carries no presence. The camera column beside each participant is a video track, so it
appears only where the connection also carries media.

## Theme

Every screen uses the shared shadcn theme (`.dark` navy palette), owned by the `tddy-ui-web`
package (`tddy-ui-web/theme.css`, which `tddy-web/src/index.css` imports) together with the shadcn
primitives (`Button`, `InlineError`, `ScrollArea`, `Select`, `Table`, `Toast`, `Tooltip`), `cn`,
`useIsMobile` and `useVisualViewport`. The kit imports nothing from `tddy-web`, generated RPC code,
ConnectRPC or LiveKit, so any web package can render the same look without depending on the app.
The standalone `ConnectionForm` and `DaemonLoginScreen` in `src/index.tsx` use theme-token
classes (`text-foreground`, `text-muted-foreground`, `text-destructive`, `border-input`,
`bg-background`) instead of inline hex, matching the rest of the app.
