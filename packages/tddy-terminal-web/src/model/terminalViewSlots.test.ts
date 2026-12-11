import { describe, expect, test } from "bun:test";
import { terminalModelKey } from "./terminalModelStore";
import { TERMINAL_VIEW_CAP, TerminalViewSlots } from "./terminalViewSlots";

const agentOf = (session: string) => terminalModelKey(session, "");
/** Five sessions' Agent terminals: alpha, beta, gamma, delta, epsilon. */
const fiveTerminals = () => ["alpha", "beta", "gamma", "delta", "epsilon"].map(agentOf);

describe("TerminalViewSlots", () => {
  test("grants a view to the first four terminals shown", () => {
    // Given
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots();

    // When
    const evicted = SHELLS.slice(0, 4).map((key) => slots.show(key));

    // Then
    expect(TERMINAL_VIEW_CAP).toBe(4);
    expect(evicted).toEqual([null, null, null, null]);
    expect(slots.granted).toEqual(SHELLS.slice(0, 4));
  });

  test("evicts the least recently shown terminal when a fifth is shown", () => {
    // Given
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots();
    SHELLS.slice(0, 4).forEach((key) => slots.show(key));

    // When
    const evicted = slots.show(SHELLS[4]);

    // Then
    expect(evicted).toBe(SHELLS[0]);
    expect(slots.holds(SHELLS[0])).toBe(false);
    expect(slots.granted).toEqual(SHELLS.slice(1, 5));
  });

  test("makes a terminal most recent again when it is shown again", () => {
    // Given — alpha shown first, then three more
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots();
    SHELLS.slice(0, 4).forEach((key) => slots.show(key));

    // When — alpha is shown again, then a fifth terminal
    slots.show(SHELLS[0]);
    const evicted = slots.show(SHELLS[4]);

    // Then — beta, now the least recent, gave way
    expect(evicted).toBe(SHELLS[1]);
    expect(slots.holds(SHELLS[0])).toBe(true);
  });

  test("never evicts the terminal being shown, even with a capacity of one", () => {
    // Given
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots(1);
    slots.show(SHELLS[0]);

    // When
    const evicted = slots.show(SHELLS[1]);

    // Then
    expect(evicted).toBe(SHELLS[0]);
    expect(slots.granted).toEqual([SHELLS[1]]);
  });

  test("frees a forgotten terminal's slot without granting it to anybody", () => {
    // Given
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots();
    SHELLS.slice(0, 2).forEach((key) => slots.show(key));

    // When
    slots.forget(SHELLS[0]);

    // Then
    expect(slots.granted).toEqual([SHELLS[1]]);
  });

  test("tells its subscribers when a slot changes hands", () => {
    // Given
    const SHELLS = fiveTerminals();
    const slots = new TerminalViewSlots(1);
    const changes: Array<readonly string[]> = [];
    slots.subscribe(() => changes.push([...slots.granted]));

    // When
    slots.show(SHELLS[0]);
    slots.show(SHELLS[1]);

    // Then
    expect(changes).toEqual([[SHELLS[0]], [SHELLS[1]]]);
  });
});

describe("terminalModelKey", () => {
  test("tells apart two terminals of one session and the same terminal of two sessions", () => {
    // When
    const keys = new Set([
      terminalModelKey("s1", ""),
      terminalModelKey("s1", "bash-1"),
      terminalModelKey("s2", "bash-1"),
    ]);

    // Then
    expect(keys.size).toBe(3);
  });
});
