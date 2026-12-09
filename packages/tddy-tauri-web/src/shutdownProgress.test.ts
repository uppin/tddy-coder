/**
 * The host's shutdown progress report, read into what the dialog shows (`#hard-stop` 5/5).
 *
 * PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md
 */

import { describe, expect, it } from "bun:test";
import { decodeShutdownProgress } from "./shutdownProgress.js";

describe("decodeShutdownProgress", () => {
  it("reads the host's report into the dialog's rows", () => {
    // Given the report the host sends for a quit with one of three agents still stopping
    const payload = {
      total: 3,
      remaining: [
        {
          session_id: "s-1",
          label: "fix login",
          task_id: "t-1",
          step: "capturing",
          elapsed_ms: 31_000,
        },
      ],
    };

    // Then the dialog reads it in its own shape
    expect(decodeShutdownProgress(payload)).toEqual({
      total: 3,
      remaining: [
        { sessionId: "s-1", label: "fix login", taskId: "t-1", step: "capturing", elapsedMs: 31_000 },
      ],
    });
  });

  it("refuses a payload that is not a report", () => {
    expect(() => decodeShutdownProgress({ total: "three" })).toThrow();
  });
});
