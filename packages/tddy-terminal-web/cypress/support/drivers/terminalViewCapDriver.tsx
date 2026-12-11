/**
 * Fluent component driver: several terminals behind one "tab strip", each owned by a component that
 * keeps its model in a {@link TerminalModelStore}, rendered through {@link TerminalViewSlots}.
 *
 * Every terminal runs on its own live terminal simulator, which advances only when the test says so.
 * Its feed is wrapped to count stream subscriptions and closes, so a test can tell a restored view
 * from a re-opened stream.
 */

import React, { useState } from "react";
import type { TerminalFeed } from "tddy-client-web/connections/terminal";
import { TerminalSession } from "../../../src/TerminalSession";
import { UploadProgressProvider } from "../../../src/rpc/uploadProgress";
import {
  TerminalModelStore,
  TerminalModelStoreContext,
  terminalModelKey,
  useOwnedTerminalModel,
} from "../../../src/model/terminalModelStore";
import { TerminalViewSlots, TerminalViewSlotsContext } from "../../../src/model/terminalViewSlots";
import { LiveTerminalSimulator } from "../../../scripts/live-terminal-sim/liveTerminalSimulator";
import { TEST_IDS } from "../testIds";

const SESSION_ID = "view-cap-session";

interface StreamCounts {
  subscriptions: number;
  closes: number;
}

/** `feed` with every `onMessage` subscription and `close` counted. */
function countedFeed(feed: TerminalFeed, counts: StreamCounts): TerminalFeed {
  return {
    ...feed,
    stream: {
      send: (data) => feed.stream.send(data),
      onMessage: (listener) => {
        counts.subscriptions += 1;
        feed.stream.onMessage(listener);
      },
      close: () => {
        counts.closes += 1;
        feed.stream.close();
      },
    },
  };
}

interface Terminal {
  readonly id: string;
  readonly simulator: LiveTerminalSimulator;
  readonly counts: StreamCounts;
  readonly feed: TerminalFeed;
}

/** The component that owns a terminal's stream, rendering its view through the slots. */
function OwnedTerminal({ terminal, shown }: { terminal: Terminal; shown: boolean }) {
  const key = terminalModelKey(SESSION_ID, terminal.id);
  useOwnedTerminalModel(key, terminal.feed);
  return (
    <TerminalSession
      feed={terminal.feed}
      modelKey={key}
      shown={shown}
      sessionToken="view-cap-token"
      sessionId={SESSION_ID}
      showBufferTextForTest
    />
  );
}

function TabStrip({ terminals }: { terminals: readonly Terminal[] }) {
  const [open, setOpen] = useState(() => terminals.map((t) => t.id));
  const [shown, setShown] = useState<string | null>(null);
  return (
    <div>
      {terminals.map((t) => (
        <span key={t.id}>
          <button type="button" data-testid={`show-${t.id}`} onClick={() => setShown(t.id)}>
            {t.id}
          </button>
          <button type="button" data-testid={`close-${t.id}`} onClick={() => setOpen((ids) => ids.filter((id) => id !== t.id))}>
            close {t.id}
          </button>
        </span>
      ))}
      <div style={{ position: "relative", height: 420, width: 760 }}>
        {terminals
          .filter((t) => open.includes(t.id))
          .map((t) => (
            <div
              key={t.id}
              data-testid={`pane-${t.id}`}
              style={{ position: "absolute", inset: 0, display: shown === t.id ? "block" : "none" }}
            >
              <OwnedTerminal terminal={t} shown={shown === t.id} />
            </div>
          ))}
      </div>
    </div>
  );
}

export function aTabStripOfTerminals(count: number) {
  const terminals: Terminal[] = Array.from({ length: count }, (_, i) => {
    const simulator = new LiveTerminalSimulator({ mode: "scroll" });
    const counts: StreamCounts = { subscriptions: 0, closes: 0 };
    return { id: `t${i + 1}`, simulator, counts, feed: countedFeed(simulator.feed, counts) };
  });
  const store = new TerminalModelStore();
  const slots = new TerminalViewSlots();
  const byId = (id: string) => {
    const terminal = terminals.find((t) => t.id === id);
    if (!terminal) throw new Error(`no terminal ${id} in this strip`);
    return terminal;
  };
  const pane = (id: string) => cy.get(`[data-testid='pane-${id}']`);
  let rememberedOffset: number | null = null;

  const liveScrollbarOf = (id: string) => {
    const text = Cypress.$(`[data-testid='pane-${id}'] [data-testid='${TEST_IDS.terminalLiveScrollbar}']`).text();
    expect(text, `${id}'s live scrollbar probe`).to.match(/^\d+,\d+,\d+$/);
    const [total, offset, len] = text.split(",").map(Number);
    return { total, offset, len };
  };

  const driver = {
    mount() {
      cy.mount(
        <UploadProgressProvider>
          <TerminalModelStoreContext.Provider value={store}>
            <TerminalViewSlotsContext.Provider value={slots}>
              <TabStrip terminals={terminals} />
            </TerminalViewSlotsContext.Provider>
          </TerminalModelStoreContext.Provider>
        </UploadProgressProvider>,
      );
      return driver;
    },

    show(id: string) {
      cy.get(`[data-testid='show-${id}']`).click();
      pane(id).find(`[data-testid='${TEST_IDS.terminal}']`, { timeout: 10000 }).should("exist");
      return driver;
    },

    showInTurn(ids: readonly string[]) {
      ids.forEach((id) => driver.show(id));
      return driver;
    },

    close(id: string) {
      cy.get(`[data-testid='close-${id}']`).click();
      return driver;
    },

    /** `id`'s program takes `steps` steps, whether or not it has a view. */
    produce(id: string, steps: number) {
      cy.then(() => byId(id).simulator.tick(steps));
      return driver;
    },

    /** One-finger drag down over `id`'s live terminal: pull earlier output into view. */
    scrollBack(id: string) {
      pane(id)
        .find(`[data-testid='${TEST_IDS.terminal}']`)
        .then(($el) => {
          const el = $el[0];
          const rect = el.getBoundingClientRect();
          const cx = rect.left + rect.width / 2;
          const startY = rect.top + rect.height * 0.2;
          const touchAt = (y: number) =>
            new Touch({ identifier: 1, target: el, clientX: cx, clientY: y, radiusX: 0, radiusY: 0, rotationAngle: 0, force: 1 });
          const fire = (type: string, touch: Touch, active: Touch[]) =>
            el.dispatchEvent(
              new TouchEvent(type, { touches: active, targetTouches: active, changedTouches: [touch], cancelable: true, bubbles: true }),
            );
          const start = touchAt(startY);
          fire("touchstart", start, [start]);
          for (let step = 1; step <= 6; step += 1) {
            const moved = touchAt(startY + step * 20);
            fire("touchmove", moved, [moved]);
          }
          const end = touchAt(startY + 120);
          fire("touchend", end, []);
        });
      cy.wrap(null, { timeout: 10000 }).should(() => {
        const { total, offset, len } = liveScrollbarOf(id);
        expect(offset, `${id}'s viewport top`).to.be.lessThan(total - len);
      });
      return driver;
    },

    rememberViewportOf(id: string) {
      cy.wrap(null, { timeout: 10000 })
        .should(() => liveScrollbarOf(id))
        .then(() => {
          rememberedOffset = liveScrollbarOf(id).offset;
        });
      return driver;
    },

    expectRenderedViews(count: number) {
      cy.get(`[data-testid='${TEST_IDS.terminal}']`, { timeout: 10000 }).should("have.length", count);
      return driver;
    },

    expectNoView(id: string) {
      pane(id).find(`[data-testid='${TEST_IDS.terminal}']`).should("not.exist");
      return driver;
    },

    expectShowing(id: string, text: string) {
      pane(id)
        .find(`[data-testid='${TEST_IDS.terminalBufferText}']`, { timeout: 10000 })
        .should("contain.text", text);
      return driver;
    },

    expectViewportRestored(id: string) {
      cy.wrap(null, { timeout: 10000 }).should(() => {
        expect(liveScrollbarOf(id).offset, `${id}'s viewport top`).to.equal(rememberedOffset);
      });
      return driver;
    },

    expectScrollbackAtLeast(id: string, lines: number) {
      pane(id)
        .find(`[data-testid='${TEST_IDS.terminalLiveScrollbackLength}']`, { timeout: 10000 })
        .should(($el) => expect(Number($el.text())).to.be.at.least(lines));
      return driver;
    },

    /** `id`'s stream was subscribed exactly once and never closed. */
    expectStreamOpenedOnce(id: string) {
      cy.wrap(null).should(() => {
        expect(byId(id).counts).to.deep.equal({ subscriptions: 1, closes: 0 });
      });
      return driver;
    },

    expectStreamClosed(id: string) {
      cy.wrap(null, { timeout: 10000 }).should(() => {
        expect(byId(id).counts.closes, `${id}'s stream closes`).to.equal(1);
      });
      return driver;
    },

    expectModelsHeld(count: number) {
      cy.wrap(null, { timeout: 10000 }).should(() => {
        expect(store.size, "models held").to.equal(count);
      });
      return driver;
    },
  };
  return driver;
}
