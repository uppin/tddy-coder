/**
 * Five live terminals behind tabs, one more than the view cap: only the four most recently shown have
 * a rendered view. Every terminal keeps its program running and its output parsed in memory, so an
 * evicted one comes back with its screen, its scrollback and its place in it.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

import { useEffect, useMemo, useState } from "react";
import type { Meta, StoryObj } from "@storybook/react";
import {
  TerminalModelStore,
  TerminalModelStoreContext,
  TerminalSession,
  TerminalViewSlots,
  TerminalViewSlotsContext,
  UploadProgressProvider,
  terminalModelKey,
  useOwnedTerminalModel,
} from "tddy-terminal-web";
import { LiveTerminalSimulator } from "tddy-terminal-web/live-terminal-sim";

const SESSION_ID = "story-view-cap";
const TERMINAL_IDS = ["t1", "t2", "t3", "t4", "t5"];
const STEP_INTERVAL_MS = 200;

function OwnedTerminal({ id, simulator, shown }: { id: string; simulator: LiveTerminalSimulator; shown: boolean }) {
  const key = terminalModelKey(SESSION_ID, id);
  useOwnedTerminalModel(key, simulator.feed);
  return (
    <TerminalSession
      feed={simulator.feed}
      modelKey={key}
      shown={shown}
      sessionToken="story-token"
      sessionId={SESSION_ID}
      showBufferTextForTest
    />
  );
}

function ViewCapStory() {
  const store = useMemo(() => new TerminalModelStore(), []);
  const slots = useMemo(() => new TerminalViewSlots(), []);
  const simulators = useMemo(
    () => TERMINAL_IDS.map(() => new LiveTerminalSimulator({ mode: "scroll" })),
    [],
  );
  const [shown, setShown] = useState(TERMINAL_IDS[0]);
  useEffect(() => {
    simulators.forEach((simulator) => simulator.start(STEP_INTERVAL_MS));
    return () => simulators.forEach((simulator) => simulator.stop());
  }, [simulators]);
  return (
    <UploadProgressProvider>
      <TerminalModelStoreContext.Provider value={store}>
        <TerminalViewSlotsContext.Provider value={slots}>
          <div style={{ display: "flex", gap: 8, marginBottom: 8 }}>
            {TERMINAL_IDS.map((id) => (
              <button key={id} type="button" data-testid={`show-${id}`} onClick={() => setShown(id)}>
                {id}
              </button>
            ))}
          </div>
          <div style={{ position: "relative", height: 420, width: 760 }}>
            {TERMINAL_IDS.map((id, i) => (
              <div
                key={id}
                data-testid={`pane-${id}`}
                style={{ position: "absolute", inset: 0, display: shown === id ? "block" : "none" }}
              >
                <OwnedTerminal id={id} simulator={simulators[i]} shown={shown === id} />
              </div>
            ))}
          </div>
        </TerminalViewSlotsContext.Provider>
      </TerminalModelStoreContext.Provider>
    </UploadProgressProvider>
  );
}

const meta: Meta<typeof ViewCapStory> = {
  title: "components/Terminal View Cap",
  component: ViewCapStory,
};

export default meta;

/** Show t1…t5 in turn, then t1 again: it was evicted, kept streaming, and comes back whole. */
export const FiveTerminalsOverTheCap: StoryObj<typeof ViewCapStory> = {};
