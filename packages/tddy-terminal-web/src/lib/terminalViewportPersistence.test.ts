import { describe, it, expect, beforeEach } from "bun:test";
import {
  loadPersistedViewport,
  savePersistedViewport,
} from "./terminalViewportPersistence";

// Bun's test environment is Node-like (no browser globals). Provide a minimal
// in-memory sessionStorage so the implementation's persistence path is exercised.
const store: Record<string, string> = {};
const mockSessionStorage = {
  getItem: (key: string) => store[key] ?? null,
  setItem: (key: string, value: string) => {
    store[key] = value;
  },
  removeItem: (key: string) => {
    delete store[key];
  },
  clear: () => {
    for (const k of Object.keys(store)) delete store[k];
  },
};
// eslint-disable-next-line @typescript-eslint/no-explicit-any
(globalThis as any).sessionStorage = mockSessionStorage;

describe("terminal viewport persistence", () => {
  beforeEach(() => {
    sessionStorage.clear();
  });

  it("round-trips a scrolled-up live viewport for the same terminal", () => {
    // Given
    savePersistedViewport("session-1", "main", { pane: "live", linesFromEnd: 12 });

    // When
    const restored = loadPersistedViewport("session-1", "main");

    // Then
    expect(restored).toEqual({ pane: "live", linesFromEnd: 12 });
  });

  it("round-trips a history page viewport for the same terminal", () => {
    // Given
    savePersistedViewport("session-1", "main", { pane: "page", linesFromEnd: 40 });

    // When
    const restored = loadPersistedViewport("session-1", "main");

    // Then
    expect(restored).toEqual({ pane: "page", linesFromEnd: 40 });
  });

  it("keeps each terminal's viewport separate from the others", () => {
    // Given
    savePersistedViewport("session-1", "main", { pane: "page", linesFromEnd: 40 });
    savePersistedViewport("session-1", "bash-1", { pane: "live", linesFromEnd: 3 });

    // When
    const main = loadPersistedViewport("session-1", "main");
    const bash = loadPersistedViewport("session-1", "bash-1");

    // Then
    expect(main).toEqual({ pane: "page", linesFromEnd: 40 });
    expect(bash).toEqual({ pane: "live", linesFromEnd: 3 });
  });
});
