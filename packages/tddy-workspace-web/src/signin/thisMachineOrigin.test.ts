/**
 * Unit tests for telling a page on the daemon's machine from one opened over the network
 * (`#vault-prompt` 1/5).
 */

import { describe, it, expect } from "bun:test";

import { isThisMachineOrigin } from "./thisMachineOrigin";

describe("a page's origin", () => {
  it("is this machine at localhost, a .localhost name, 127.0.0.0/8 or [::1]", () => {
    // Given / When
    const decided = [
      "http://localhost:8899",
      "https://localhost",
      "tauri://localhost",
      "http://tauri.localhost",
      "http://127.0.0.1:8899",
      "http://127.8.9.10",
      "http://[::1]:8899",
    ].map(isThisMachineOrigin);

    // Then
    expect(decided).toEqual([true, true, true, true, true, true, true]);
  });

  it("is elsewhere at a LAN, public or look-alike name", () => {
    // Given / When
    const decided = [
      "http://192.168.1.20:8899",
      "http://10.4.66.10",
      "http://mantas-udoo-ros.local:8899",
      "https://tddy.example.com",
      "http://localhost.example.com",
      "http://127.0.0.1.nip.io",
    ].map(isThisMachineOrigin);

    // Then
    expect(decided).toEqual([false, false, false, false, false, false]);
  });

  it("is elsewhere when it cannot be parsed", () => {
    // Given / When / Then
    expect(isThisMachineOrigin("not an origin")).toBe(false);
  });
});
