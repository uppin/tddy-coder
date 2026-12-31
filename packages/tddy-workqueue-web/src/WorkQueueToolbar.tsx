/**
 * The queue's own controls, on one line above its tasks: "+ New task", and a "⋯" menu holding the
 * queue's occasional actions — landing a range of waves.
 */

import type React from "react";
import { Button } from "tddy-ui-web";
import { LandWaves, type LandResultView } from "./LandAndPropagate";
import { OverflowMenu } from "./OverflowMenu";

export interface WorkQueueToolbarProps {
  onNewTask: () => void;
  /** Landing, when the daemon can land and the queue has waves; absent: no queue menu. */
  land?: { waveCount: number; onLand: (fromWave: number, toWave: number) => void; results: LandResultView[] };
}

export function WorkQueueToolbar({ onNewTask, land }: WorkQueueToolbarProps): React.ReactElement {
  return (
    <div data-testid="work-queue-toolbar" className="flex flex-shrink-0 items-center justify-end gap-1 p-3 pb-0">
      <Button data-testid="work-item-add-btn" size="sm" variant="outline" onClick={onNewTask}>
        + New task
      </Button>
      {land && (
        <OverflowMenu testId="work-queue-menu" label="More queue actions">
          <LandWaves waveCount={land.waveCount} onLand={land.onLand} results={land.results} />
        </OverflowMenu>
      )}
    </div>
  );
}
