import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * `bazel/libwebrtc.bzl` pins the libwebrtc release that `webrtc-sys-build` hard-codes. The crate's own
 * constant is not in this repository, so the pin names the crate version it was read from: a bump of
 * the locked crate fails here until both are looked at again.
 */

const ROOT = join(import.meta.dir, "..");
const BZL = readFileSync(join(ROOT, "bazel", "libwebrtc.bzl"), "utf8");

const constant = (name: string) => new RegExp(`^${name} = "([^"]+)"$`, "m").exec(BZL)?.[1];

describe("the pinned libwebrtc", () => {
  test("was read from the webrtc-sys-build version Cargo.lock locks", () => {
    // Given
    const lock = readFileSync(join(ROOT, "Cargo.lock"), "utf8");
    const locked = /\[\[package\]\]\nname = "webrtc-sys-build"\nversion = "([^"]+)"/.exec(lock)?.[1];

    // Then
    expect(locked).toBeDefined();
    expect(constant("WEBRTC_SYS_BUILD_VERSION")).toBe(locked!);
  });

  test("names one release and the archive of every host that builds here", () => {
    expect(constant("WEBRTC_TAG")).toMatch(/^webrtc-[0-9a-f]+$/);
    for (const host of ["linux-x64", "linux-arm64", "mac-x64", "mac-arm64"]) {
      expect(BZL).toMatch(new RegExp(`"webrtc-${host}-release\\.zip", "[0-9a-f]{64}"`));
    }
  });
});
