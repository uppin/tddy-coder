/**
 * The queue's own controls, on one line above its tasks: "+ New task", and a "⋯" menu holding the
 * queue's occasional actions — showing the PR-stack relations, landing a range of waves.
 */

import type React from "react";
import { Button } from "tddy-ui-web";
import { LandWaves, type LandResultView } from "./LandAndPropagate";
import { Network } from "lucide-react";
import { OverflowMenu, OverflowMenuItem } from "./OverflowMenu";
import { WorkQueueLimits, type WorkQueueLimitsProps } from "./WorkQueueLimits";

export interface WorkQueueToolbarProps {
  onNewTask: () => void;
  /** Landing, when the daemon can land and the queue has waves; absent: no queue menu. */
  land?: { waveCount: number; onLand: (fromWave: number, toWave: number) => void; results: LandResultView[] };
  /** The PR-stack relations toggle, when the queue has relations to draw; absent: not offered. */
  relations?: { shown: boolean; onToggle: () => void };
  /** `#queue-truth` 6/12: the limits that hold a ready item back, when the daemon can set them. */
  limits?: WorkQueueLimitsProps;
}

export function WorkQueueToolbar({ onNewTask, land, relations, limits }: WorkQueueToolbarProps): React.ReactElement {
  return (
    <div data-testid="work-queue-toolbar" className="flex flex-shrink-0 items-center justify-end gap-1 p-3 pb-0">
      {limits && <WorkQueueLimits {...limits} />}
      <Button data-testid="work-item-add-btn" size="sm" variant="outline" onClick={onNewTask}>
        + New task
      </Button>
      {(land || relations) && (
        <OverflowMenu testId="work-queue-menu" label="More queue actions">
          {relations && (
            <OverflowMenuItem
              data-testid="work-queue-show-relations"
              role="menuitemcheckbox"
              aria-checked={relations.shown}
              icon={<Network className="h-4 w-4" aria-hidden />}
              onClick={relations.onToggle}
            >
              {relations.shown ? "Hide stack relations" : "Show stack relations"}
            </OverflowMenuItem>
          )}
          {land && <LandWaves waveCount={land.waveCount} onLand={land.onLand} results={land.results} />}
        </OverflowMenu>
      )}
    </div>
  );
}
