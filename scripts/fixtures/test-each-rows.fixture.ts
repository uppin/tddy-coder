import { describe, expect, test } from "bun:test";

/** Rows whose arrays only the table holds. `scripts/keep-test-tables.test.ts` runs this file while garbage is collected all the time. */

for (let table = 0; table < 5; table++) {
  test.each([[[]], [["one"]], [["one", "two"]]])("a row of a test: %p", (row) => {
    expect(Array.isArray(row)).toBe(true);
  });

  describe.each([[["one"]], [["one", "two"]]])("a row of a group: %p", (row) => {
    test("is the array it was", () => {
      expect(Array.isArray(row)).toBe(true);
    });
  });
}
