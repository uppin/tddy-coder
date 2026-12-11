/**
 * The terminal's two scroll modes, each on a live simulated program that keeps producing output:
 *
 * - **Scroll mode** — a program printing lines on the normal screen. The wheel scrolls the live
 *   terminal's own scrollback; while scrolled up, output keeps arriving below and "Jump to live ↓"
 *   returns to it.
 * - **Full-screen mode** — a program on the alternate screen that tracks the mouse and repaints
 *   continuously. The terminal keeps no scrollback; the wheel goes to the program, which shows the
 *   reports it received.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-live-scrollback.md
 */

import { useEffect, useMemo } from "react";
import type { Meta, StoryObj } from "@storybook/react";
import { TerminalSession, UploadProgressProvider } from "tddy-terminal-web";
import {
  LiveTerminalSimulator,
  type LiveTerminalMode,
} from "tddy-terminal-web/live-terminal-sim";

/** How often the simulated program takes a step while a story is open. */
const STEP_INTERVAL_MS = 150;

function LiveTerminalStory({ mode }: { mode: LiveTerminalMode }) {
  const simulator = useMemo(() => new LiveTerminalSimulator({ mode }), [mode]);
  useEffect(() => {
    simulator.start(STEP_INTERVAL_MS);
    return () => simulator.stop();
  }, [simulator]);
  return (
    <div style={{ height: 420, width: 760, position: "relative" }}>
      <UploadProgressProvider>
        <TerminalSession
          feed={simulator.feed}
          sessionToken="story-token"
          sessionId={`story-${mode}`}
          showBufferTextForTest
        />
      </UploadProgressProvider>
    </div>
  );
}

const meta: Meta<typeof LiveTerminalStory> = {
  title: "components/Terminal Scroll Modes",
  component: LiveTerminalStory,
};

export default meta;

type Story = StoryObj<typeof LiveTerminalStory>;

/** Normal-screen output that keeps scrolling; wheel up to read back while it streams. */
export const ScrollMode: Story = { args: { mode: "scroll" } };

/** A full-screen, mouse-tracking program that keeps repainting; the wheel reaches the program. */
export const FullScreenMode: Story = { args: { mode: "fullscreen" } };
