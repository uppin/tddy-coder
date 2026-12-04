/**
 * The four kinds of session NewSessionModal starts (n34), in the order its kind picker lists them.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md
 */
export type NewSessionKind = "coding" | "orchestrator" | "main-checkout" | "shell";

export const NEW_SESSION_KINDS: readonly NewSessionKind[] = ["coding", "orchestrator", "main-checkout", "shell"];

/** What the modal preselects when nothing was remembered: what the project "+" always started. */
export const DEFAULT_NEW_SESSION_KIND: NewSessionKind = "orchestrator";
