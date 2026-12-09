/**
 * A key passphrase a session is waiting on, as an inbox item of that session (`#key-unlock` 2/7).
 *
 * Rendered in two places from the same component: the sessions drawer row (`variant="row"`) and the
 * session view (`variant="banner"`). Both read the session's pending passphrase from
 * `sessionNotificationRegistry` — folded from the `PENDING_PASSPHRASE` session notification, which
 * names the host and the prompt and never the key — and both open `HostPassphraseDialog` bound to
 * **that** prompt id on **that** host (`useHostPromptAnswer(daemonInstanceId, …, promptId)`), so the
 * answer goes back to the host that raised it, a peer daemon's included.
 *
 * The key path, its fingerprint and the key the answer is encrypted under come from the operator's
 * own prompt feed (`StreamHostPrompts`, scoped to the GitHub user), not from the notification. A
 * notification whose prompt that feed does not carry is another operator's key: it reads as theirs
 * and offers no dialog.
 *
 * Renders nothing while the session waits on no passphrase.
 *
 * Test ids: `session-pending-passphrase-<variant>-<sessionId>` (the item) and
 * `session-pending-passphrase-unlock-<variant>-<sessionId>` (its "Unlock key" control, present only
 * for a prompt this operator can answer).
 *
 * PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md
 */

import type React from "react";

export interface PendingPassphraseItemProps {
  /** The session whose pending passphrase this item offers to answer. */
  sessionId: string;
  /** The session's label, which the dialog names as the one the key is needed by. */
  sessionLabel: string;
  /** `row`: the drawer row's attention item. `banner`: the session view's. */
  variant: "row" | "banner";
}

export function PendingPassphraseItem({
  sessionId,
  sessionLabel,
  variant,
}: PendingPassphraseItemProps): React.ReactElement | null {
  // TODO(prompt-inbox): implement — read the session's pending passphrase from the registry, offer
  // "Unlock key" when this operator's feed carries the prompt, and open `HostPassphraseDialog`.
  void sessionId;
  void sessionLabel;
  void variant;
  return null;
}
