import type React from "react";
import { NEW_SESSION_KINDS, type NewSessionKind } from "./newSessionKind";

/** Why the modal cannot offer `kind` right now; empty when it can. */
export type NewSessionKindRefusal = Partial<Record<NewSessionKind, string>>;

export interface NewSessionModalKindPickerProps {
  /** The kind the picker has selected — the one the modal's fields serve. */
  kind: NewSessionKind;
  onChoose: (kind: NewSessionKind) => void;
  /** Why each kind that cannot be offered right now is disabled; absent for an offered one. */
  refusals: NewSessionKindRefusal;
}

const KIND_LABELS: Record<NewSessionKind, string> = {
  coding: "Coding",
  orchestrator: "Orchestrator",
  "main-checkout": "Main checkout",
  shell: "Shell",
};

/**
 * The kind picker above the modal's controls (n34): one button per kind, the selected one pressed,
 * a kind the chosen host cannot serve disabled with the reason on the button itself.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (2)
 */
export function NewSessionModalKindPicker({
  kind,
  onChoose,
  refusals,
}: NewSessionModalKindPickerProps): React.ReactElement {
  return (
    <div className="flex flex-wrap gap-2" role="group" aria-label="Session kind">
      {NEW_SESSION_KINDS.map((option) => {
        const refusal = refusals[option];
        const selected = option === kind;
        return (
          <button
            key={option}
            type="button"
            data-testid={`new-session-modal-kind-${option}`}
            aria-pressed={selected}
            disabled={refusal !== undefined}
            title={refusal}
            onClick={() => onChoose(option)}
            className={
              "rounded-md border px-3 py-1.5 text-sm " +
              (selected
                ? "border-primary bg-primary/10 font-medium"
                : "border-border hover:bg-muted/50") +
              (refusal !== undefined ? " cursor-not-allowed opacity-50" : "")
            }
          >
            {KIND_LABELS[option]}
            {refusal !== undefined && (
              <span className="ml-2 text-xs font-normal text-muted-foreground">{refusal}</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
