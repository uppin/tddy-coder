/**
 * Unit tests for the kind NewSessionModal preselects (n34): the last one started from it in this
 * browser, else Orchestrator — whatever the storage holds or however it fails.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (2)
 */

import { describe, expect, it } from "bun:test";
import { LAST_USED_KIND_KEY, readLastUsedKind, rememberLastUsedKind, type KindStorage } from "./lastUsedKind";

/** An in-memory storage holding `entries`. */
function aStorageHolding(entries: Record<string, string> = {}): KindStorage & { entries: Record<string, string> } {
  return {
    entries,
    getItem: (key) => entries[key] ?? null,
    setItem: (key, value) => {
      entries[key] = value;
    },
  };
}

/** A storage whose every access throws, as a private window's or blocked site data's does. */
const A_STORAGE_THAT_THROWS: KindStorage = {
  getItem: () => {
    throw new Error("SecurityError: storage is disabled");
  },
  setItem: () => {
    throw new Error("SecurityError: storage is disabled");
  },
};

describe("readLastUsedKind", () => {
  it("is Orchestrator when nothing was remembered", () => {
    // Given
    const storage = aStorageHolding();

    // When / Then
    expect(readLastUsedKind(storage)).toBe("orchestrator");
  });

  it("is the kind remembered last", () => {
    // Given
    const storage = aStorageHolding({ [LAST_USED_KIND_KEY]: "shell" });

    // When / Then
    expect(readLastUsedKind(storage)).toBe("shell");
  });

  it("is Orchestrator when the stored value names no kind", () => {
    // Given
    const storage = aStorageHolding({ [LAST_USED_KIND_KEY]: "telepathy" });

    // When / Then
    expect(readLastUsedKind(storage)).toBe("orchestrator");
  });

  it("is Orchestrator when the storage cannot be read", () => {
    // When / Then
    expect(readLastUsedKind(A_STORAGE_THAT_THROWS)).toBe("orchestrator");
  });

  it("is Orchestrator when the browser offers no storage", () => {
    // When / Then
    expect(readLastUsedKind(null)).toBe("orchestrator");
  });
});

describe("rememberLastUsedKind", () => {
  it("a remembered kind is the one read back", () => {
    // Given
    const storage = aStorageHolding();

    // When
    rememberLastUsedKind(storage, "main-checkout");

    // Then
    expect(readLastUsedKind(storage)).toBe("main-checkout");
  });

  it("a storage that cannot be written is ignored", () => {
    // When / Then
    expect(() => rememberLastUsedKind(A_STORAGE_THAT_THROWS, "coding")).not.toThrow();
  });
});
