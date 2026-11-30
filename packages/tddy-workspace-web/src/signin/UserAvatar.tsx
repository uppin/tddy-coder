import { useAuth } from "tddy-client-web";
import { useEffect, useRef, useState } from "react";
import type { GitHubUser } from "tddy-client-web/gen/auth_pb";
import { Button } from "tddy-ui-web";

/**
 * Unobtrusive indicator shown in the top bar while the shared session store is minting a fresh
 * access token (e.g. right after the device wakes). Renders nothing when no refresh is in flight.
 */
function SessionRefreshIndicator() {
  const { isRefreshing } = useAuth();
  if (!isRefreshing) {
    return null;
  }
  return (
    <span
      data-testid="session-refreshing-indicator"
      className="text-xs text-muted-foreground"
      title="Refreshing session…"
    >
      Refreshing…
    </span>
  );
}

/**
 * Compact top-bar identity: just the avatar + username, acting as a trigger for a small profile
 * menu. "Sign out" lives inside that menu (click the username to reveal it) rather than sitting
 * permanently in the header.
 */
export function UserAvatar({
  user,
  onLogout,
}: {
  user: GitHubUser;
  onLogout: () => void;
}) {
  // Non-empty when GitHub has stopped accepting this login's token: GitHub's answer.
  const { githubCredentialProblem: problem } = useAuth();
  const [open, setOpen] = useState(false);
  // The problem text the tooltip was dismissed for: a new answer re-shows it; a reload re-shows
  // it (dismissal is component state, not persisted).
  const [dismissed, setDismissed] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const handler = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [open]);

  const showTooltip = problem !== "" && dismissed !== problem;

  return (
    <div ref={ref} className="relative inline-flex items-center gap-2 shrink-0">
      <SessionRefreshIndicator />
      <button
        type="button"
        aria-label={problem ? "Open profile menu — sign in again" : "Open profile menu"}
        aria-expanded={open}
        aria-haspopup="menu"
        data-testid="user-profile-trigger"
        onClick={() => setOpen((o) => !o)}
        className="relative inline-flex items-center gap-2 rounded-md px-1.5 py-1 text-sm hover:bg-muted transition-colors"
      >
        <img
          data-testid="user-avatar"
          src={user.avatarUrl}
          alt={user.login}
          className="size-6 rounded-full"
        />
        <span data-testid="user-login" className="max-w-[10rem] truncate">
          {user.login}
        </span>
        {problem ? (
          <span
            data-testid="user-profile-attention"
            aria-hidden="true"
            className="absolute -top-1 -right-1 flex size-4 items-center justify-center rounded-full bg-red-500 text-[10px] font-bold text-white"
          >
            !
          </span>
        ) : null}
      </button>
      {showTooltip ? (
        <div
          role="alert"
          data-testid="github-signin-again-tooltip"
          className="absolute top-full right-0 z-[1000] mt-1 w-64 rounded-md border border-border bg-popover p-3 text-sm text-popover-foreground shadow-md"
        >
          <p>Sign in again: GitHub no longer accepts this login&apos;s token.</p>
          <p className="mt-1 break-words text-xs text-muted-foreground">{problem}</p>
          <div className="mt-2 flex items-center justify-end gap-2">
            <button
              type="button"
              data-testid="github-signin-again-dismiss"
              aria-label="Dismiss"
              onClick={() => setDismissed(problem)}
              className="rounded-sm px-2 py-1 text-xs hover:bg-muted"
            >
              ×
            </button>
            <button
              type="button"
              data-testid="github-signin-again-action"
              onClick={() => {
                setOpen(false);
                onLogout();
              }}
              className="rounded-sm bg-primary px-2 py-1 text-xs text-primary-foreground"
            >
              Sign in again
            </button>
          </div>
        </div>
      ) : null}
      {open ? (
        <div
          role="menu"
          className="absolute top-full right-0 z-[1000] mt-1 min-w-[10rem] overflow-hidden rounded-md border border-border bg-popover p-1 text-popover-foreground shadow-md"
        >
          {problem ? (
            <p
              data-testid="profile-menu-github-problem"
              className="break-words px-3 py-2 text-xs text-muted-foreground"
            >
              {problem}
            </p>
          ) : null}
          <Button
            type="button"
            variant="ghost"
            className="h-auto w-full justify-start rounded-sm px-3 py-2 font-normal"
            role="menuitem"
            data-testid="logout-button"
            onClick={() => {
              setOpen(false);
              onLogout();
            }}
          >
            Sign out
          </Button>
        </div>
      ) : null}
    </div>
  );
}
