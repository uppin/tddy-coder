/**
 * Tests: app state readers for the app debug tools (`#app-debug` n4, threat T9).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

import { describe, it, expect } from "bun:test";
import {
  DEBUG_STATE_TRUNCATION_MARKER,
  listDebugStateReaders,
  readDebugState,
  registerDebugStateReader,
} from "./stateReaders";

describe("debug state readers (acceptance)", () => {
  it("lists and reads only registered readers", () => {
    // Given one registered reader
    const unregister = registerDebugStateReader("sessions.runtime", () => ({ attached: 2 }));

    // When the readers are listed and read, including a name nobody registered
    const names = listDebugStateReaders();
    const read = readDebugState("sessions.runtime");
    const unknown = readDebugState("auth.tokens");
    unregister();

    // Then only the registered one exists, and it reads as JSON
    expect(names).toContain("sessions.runtime");
    expect(names).not.toContain("auth.tokens");
    expect(read).toEqual({ name: "sessions.runtime", json: '{"attached":2}', truncated: false });
    expect(unknown).toBeUndefined();
  });

  it("truncates a reader result over the cap with a marker", () => {
    // Given a reader whose value is larger than the cap
    const unregister = registerDebugStateReader("big", () => ({ blob: "x".repeat(500) }));

    // When it is read with a cap of 100
    const read = readDebugState("big", 100);
    unregister();

    // Then the JSON is cut to the cap and marked
    expect(read?.truncated).toBe(true);
    expect(read?.json.length).toBe(100 + DEBUG_STATE_TRUNCATION_MARKER.length);
    expect(read?.json.endsWith(DEBUG_STATE_TRUNCATION_MARKER)).toBe(true);
  });
});

describe("debug state readers (unit)", () => {
  it("unregistering removes the reader, and a second registration replaces the first", () => {
    // Given a name registered twice
    const first = registerDebugStateReader("hosts", () => "first");
    const second = registerDebugStateReader("hosts", () => "second");

    // When read, then unregistered
    const read = readDebugState("hosts");
    second();
    first();

    // Then the latest registration answered, and the name is gone afterwards
    expect(read?.json).toBe('"second"');
    expect(listDebugStateReaders()).not.toContain("hosts");
  });

  it("reports a reader that throws as an error value rather than throwing", () => {
    // Given a reader that throws
    const unregister = registerDebugStateReader("broken", () => {
      throw new Error("store not ready");
    });

    // When it is read
    const read = readDebugState("broken");
    unregister();

    // Then the read answers the error, so one broken store does not fail the tool
    expect(read?.json).toBe(JSON.stringify({ error: "store not ready" }));
  });
});
