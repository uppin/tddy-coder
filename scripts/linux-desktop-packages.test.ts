import { describe, expect, test } from "bun:test";
import { closure, compareVersions, newest, parseIndex, snapshotToResolve } from "./linux-desktop-packages";

/**
 * The desktop sysroot's package list is resolved from Ubuntu's `Packages` indices: newest version of each
 * package, then its dependencies. These tests feed the resolver index text, with no network.
 */

const BASE = "https://snapshot.ubuntu.com/ubuntu/20261220T000000Z";

const paragraph = (name: string, version: string, fields: string[] = []) =>
  [`Package: ${name}`, `Version: ${version}`, `Filename: pool/${name}_${version}.deb`, `SHA256: ${name}-${version}`, ...fields].join(
    "\n",
  );

const anIndex = (...paragraphs: string[]) => parseIndex(paragraphs.join("\n\n"), BASE);

const namesIn = (entries: { name: string }[]) => entries.map((entry) => entry.name);

describe("compareVersions", () => {
  test.each([
    ["2.35-0ubuntu3.9", "2.35-0ubuntu3.10"],
    ["2.35-0ubuntu3", "2.35-0ubuntu3.1"],
    ["1.2.3~rc1-1", "1.2.3-1"],
    ["9.0-1", "1:1.0-1"],
  ])("orders %s below %s, as dpkg does", (older, newer) => {
    expect(compareVersions(older, newer)).toBe(-1);
    expect(compareVersions(newer, older)).toBe(1);
  });
});

describe("the resolved package list", () => {
  test("takes the newest version of a package, whichever suite holds it", () => {
    // Given
    const release = anIndex(paragraph("libc6-dev", "2.35-0ubuntu3"));
    const updates = anIndex(paragraph("libc6-dev", "2.35-0ubuntu3.11"));

    // When
    const packages = newest([updates, release]);

    // Then
    expect(packages.get("libc6-dev")?.url).toBe(`${BASE}/pool/libc6-dev_2.35-0ubuntu3.11.deb`);
  });

  test("follows Depends and Pre-Depends, taking the first alternative an index holds", () => {
    // Given
    const packages = newest([
      anIndex(
        paragraph("webkit-dev", "1", ["Depends: webkit (= 1), pkgconf | pkg-config:any", "Pre-Depends: libc (>= 2)"]),
        paragraph("webkit", "1"),
        paragraph("pkg-config", "1"),
        paragraph("libc", "2"),
      ),
    ]);

    // When
    const resolved = closure(packages, ["webkit-dev"], new Set());

    // Then
    expect(namesIn(resolved)).toEqual(["libc", "pkg-config", "webkit", "webkit-dev"]);
  });

  test("satisfies a virtual package by one that provides it", () => {
    // Given
    const packages = newest([
      anIndex(paragraph("gtk-dev", "1", ["Depends: libgl-dev-virtual"]), paragraph("mesa-dev", "1", ["Provides: libgl-dev-virtual"])),
    ]);

    // When
    const resolved = closure(packages, ["gtk-dev"], new Set());

    // Then
    expect(namesIn(resolved)).toEqual(["gtk-dev", "mesa-dev"]);
  });

  test("leaves out a left-out package and everything only it depends on", () => {
    // Given
    const packages = newest([
      anIndex(
        paragraph("gtk-dev", "1", ["Depends: adwaita-icon-theme"]),
        paragraph("adwaita-icon-theme", "1", ["Depends: hicolor-icon-theme"]),
        paragraph("hicolor-icon-theme", "1"),
      ),
    ]);

    // When
    const resolved = closure(packages, ["gtk-dev"], new Set(["adwaita-icon-theme"]));

    // Then
    expect(namesIn(resolved)).toEqual(["gtk-dev"]);
  });

  test("refuses a dependency no index holds", () => {
    // Given
    const packages = newest([anIndex(paragraph("gtk-dev", "1", ["Depends: libmissing"]))]);

    // Then
    expect(() => closure(packages, ["gtk-dev"], new Set())).toThrow("gtk-dev depends on libmissing");
  });
});

describe("the snapshot to resolve", () => {
  const committed = "20261220T000000Z";

  test("is the committed one with no argument, so a run reproduces the committed list", () => {
    expect(snapshotToResolve([], committed)).toBe(committed);
  });

  test("is the one --snapshot names", () => {
    expect(snapshotToResolve(["--snapshot", "20270101T000000Z"], committed)).toBe("20270101T000000Z");
  });

  test.each([[["--snapshto", "20270101T000000Z"]], [["--snapshot"]], [["--snapshot", "yesterday"]]])(
    "is refused for %j, rather than taken as the committed one",
    (args) => {
      expect(() => snapshotToResolve(args, committed)).toThrow("usage:");
    },
  );
});
