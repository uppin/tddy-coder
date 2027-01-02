/**
 * Asks the operator whether a session on another host may set something up on this one
 * (`#remote-deploy` 1/9): allow it for a scope — this session, this project, or until revoked — or
 * decline it. The subject names the requesting session, its host, the project, the action and the
 * target; it is never a secret.
 *
 * The answer is a `host.CrossHostApprovalAnswer` carrying the chosen scope, sent through the
 * operator prompt store like any other prompt's answer; declining is the prompt's decline.
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md
 */

import { CrossHostGrantScope } from "tddy-client-web/gen/host_pb";

export const CROSS_HOST_APPROVAL_CARD_TEST_ID = "cross-host-approval-card";

export interface CrossHostApprovalCardProps {
  /** The host whose resources the action touches, and which raised the prompt. */
  hostId: string;
  /** Who asks for what, on what. Never a secret. */
  subject: string;
  /** When the prompt stops being answerable. Omitted when unknown. */
  expiresAtUnixMs?: number;
  onAllow: (scope: CrossHostGrantScope) => void;
  onDecline: () => void;
}

// TODO(cross-host-approval): implement — the subject, a scope choice (default: this project), Allow
// and Decline.
export function CrossHostApprovalCard(_props: CrossHostApprovalCardProps) {
  return null;
}
