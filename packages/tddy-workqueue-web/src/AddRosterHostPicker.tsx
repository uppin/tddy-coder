/**
 * The Add-host picker of the Work Queue pane's Hosts section (`#host-roster` 10/10): a trigger that
 * opens one option per candidate host; picking one adds it to the roster and closes the picker.
 *
 * The section only hands over candidates that are not on the roster already, so an option is never
 * offered for a host the pane already shows.
 *
 * Test ids: `hosts-roster-add`, `hosts-roster-add-option-<hostId>`.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import React, { useState } from "react";
import type { AddableHostView } from "./hostsRosterView";

export interface AddRosterHostPickerProps {
  candidates: ReadonlyArray<AddableHostView>;
  onAdd(hostId: string): void;
}

export function AddRosterHostPicker(props: AddRosterHostPickerProps): React.ReactElement {
  const { candidates, onAdd } = props;
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <button
        type="button"
        data-testid="hosts-roster-add"
        aria-expanded={open}
        className="rounded-md border border-border bg-background px-2 py-1 text-xs text-muted-foreground hover:bg-muted"
        onClick={() => setOpen((wasOpen) => !wasOpen)}
      >
        Add host
      </button>
      {open && (
        <ul
          data-testid="hosts-roster-add-options"
          className="absolute right-0 z-10 mt-1 w-72 rounded-md border border-border bg-background p-1 shadow-md"
        >
          {candidates.map((candidate) => (
            <li key={candidate.hostId}>
              <button
                type="button"
                data-testid={`hosts-roster-add-option-${candidate.hostId}`}
                className="flex w-full items-center justify-between gap-2 rounded px-2 py-1.5 text-left text-xs hover:bg-muted"
                onClick={() => {
                  onAdd(candidate.hostId);
                  setOpen(false);
                }}
              >
                <span className="truncate text-foreground">{candidate.label}</span>
                <span className="text-muted-foreground">{candidate.kind}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
