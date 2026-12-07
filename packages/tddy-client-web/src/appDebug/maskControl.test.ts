/**
 * Unit tests: a window's `debug` mask under the app debug tools (`#app-debug` n2).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

import { describe, it, expect } from "bun:test";
import { createMaskControl, ForeignNamespaceError } from "./maskControl";

function aWindowConfiguredWith(mask: string) {
  const applied: string[] = [];
  const control = createMaskControl({ configured: () => mask, apply: (next) => applied.push(next) });
  return { control, applied };
}

describe("a window's debug mask", () => {
  it("refuses a namespace outside tddy:* and leaves the running mask alone", () => {
    // Given a window on its configured mask
    const { control, applied } = aWindowConfiguredWith("tddy:term:*");

    // When a mask naming a foreign namespace is set
    // Then it is refused, and nothing was applied
    expect(() => control.set("tddy:rpc:*,express:*")).toThrow(ForeignNamespaceError);
    expect(control.current()).toBe("tddy:term:*");
    expect(applied).toEqual([]);
  });

  it("resets to the configured mask", () => {
    // Given a window running a mask a tool set
    const { control, applied } = aWindowConfiguredWith("tddy:term:*");
    control.set("tddy:rpc:*");

    // When it is reset
    control.reset();

    // Then the configured mask runs again
    expect(control.current()).toBe("tddy:term:*");
    expect(applied).toEqual(["tddy:rpc:*", "tddy:term:*"]);
  });

  it("accepts an empty mask, switching every namespace off", () => {
    // Given a window on its configured mask
    const { control } = aWindowConfiguredWith("tddy:term:*");

    // When the empty mask is set
    control.set("");

    // Then nothing is enabled
    expect(control.current()).toBe("");
  });
});
