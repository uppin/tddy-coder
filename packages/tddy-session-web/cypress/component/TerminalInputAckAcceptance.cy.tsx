/**
 * Acceptance tests — input-offset accounting and the enqueued-input overlay's ACK behavior.
 *
 * docs/ft/web/enqueued-input-overlay.md
 *
 * Two behaviors are pinned here:
 *
 *  A. Wire contract — every input message the terminal sends up its bidi
 *     `StreamSessionTerminalIO` stream carries a cumulative byte offset: for consecutive messages
 *     `offset[i] == offset[i-1] + data[i].length`, and the first one's offset equals its own byte
 *     length. Exercised through the real `GrpcSessionTerminal` against an in-memory
 *     TerminalSessionService backend that answers each message with an ACK frame.
 *
 *  B. Overlay timing / collapse — through the real `useEnqueuedInput` hook: the overlay appears
 *     only after 500ms without an ACK, collapses from the front as prefix offsets are ACKed
 *     ("HELLO WORLD" + ack 3 -> "LO WORLD"), hides once fully ACKed, and never appears when the
 *     ACK beats the threshold.
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  SessionTerminalOutputSchema,
  TerminalSessionService,
  type SessionTerminalInput,
  type SessionTerminalOutput,
} from "tddy-client-web/gen/terminal_session_pb";
import { GrpcSessionTerminal } from "../../src/GrpcSessionTerminal";
import { useEnqueuedInput } from "tddy-terminal-web";
import { EnqueuedInputOverlay } from "tddy-terminal-web";
import { UploadProgressProvider } from "tddy-terminal-web";
import { byTestId, TEST_IDS } from "../support/testIds";

// ---------------------------------------------------------------------------
// A. Wire contract — cumulative byte offset on every input message of the bidi stream
// ---------------------------------------------------------------------------

/**
 * Backend whose bidi `StreamSessionTerminalIO` records every message the client sends and answers
 * each input message with the ACK frame the daemon would send once the bytes reached the PTY —
 * empty data, `ackedInputOffset` = the cumulative offset that message carried.
 */
function aRecordingBackend() {
  const messages: SessionTerminalInput[] = [];
  const backend = anInMemoryRpcBackend().implement(TerminalSessionService, {
    async *streamSessionTerminalIO(requests: AsyncIterable<SessionTerminalInput>) {
      const acks: SessionTerminalOutput[] = [];
      // Widened by hand: assigned only inside the stream's closure, so TS would narrow it to `null`.
      let wake = null as (() => void) | null;
      void (async () => {
        for await (const message of requests) {
          messages.push(message);
          if (message.data.length === 0) continue;
          acks.push(
            create(SessionTerminalOutputSchema, {
              ackedInputOffset: message.inputOffset,
              sessionId: message.sessionId,
              terminalId: message.terminalId || "main",
            }),
          );
          wake?.();
        }
      })();
      // Long-lived stream that carries only ACKs — Part A asserts on what the client sends.
      for (;;) {
        while (acks.length > 0) yield acks.shift() as SessionTerminalOutput;
        await new Promise<void>((resolve) => {
          wake = resolve;
        });
        wake = null;
      }
    },
  });
  /** The input messages — every message after the opening one, which names the terminal. */
  const inputs = () => messages.slice(1);
  return { backend, messages, inputs };
}

describe("Terminal input offset — wire contract", () => {
  it("sends a cumulative byte offset on each input message of the terminal stream", () => {
    // Given — a connected terminal on a desktop-sized screen, whose input flows over the in-memory
    // backend. At the default 500px viewport the terminal counts as mobile and makes its input
    // read-only until the on-screen keyboard is asked for, so typing would only land if it raced
    // ahead of the terminal's setup.
    cy.viewport(1280, 800);
    const recording = aRecordingBackend();
    const client = createClient(TerminalSessionService, recording.backend.transport());

    cy.mount(
      <UploadProgressProvider>
        <div style={{ height: 400, width: 800, position: "relative" }}>
          <GrpcSessionTerminal
            sessionId="01900000-0000-7000-8000-0000000000aa"
            sessionToken="fake-token"
            client={client}
            connected={{ sessionId: "01900000-0000-7000-8000-0000000000aa", controlToken: "lease-1" }}
          />
        </div>
      </UploadProgressProvider>,
    );
    byTestId(TEST_IDS.terminal, { timeout: 10000 }).should(
      "have.attr",
      "data-terminal-ready",
      "true",
    );

    // When — the user types into the real terminal. Clicking the terminal focuses it via
    // xterm.js's canvas mousedown handler (the container only becomes focusable once
    // xterm.js has set contenteditable/tabindex on ready, which `cy.click()`'s actionability
    // waits for; `cy.focus()` would reject it as non-focusable before that attribute lands).
    byTestId(TEST_IDS.terminal).click().type("abc");

    // Then — offsets are the running byte total of everything sent (keystrokes + any resize OSC)
    cy.wrap(recording)
      .should((r) => {
        // wait until the three keystrokes have been recorded
        expect(r.inputs().length).to.be.greaterThan(2);
      })
      .then((r: ReturnType<typeof aRecordingBackend>) => {
        const calls = r.inputs();
        expect(Number(calls[0].inputOffset)).to.equal(calls[0].data.length);
        for (let i = 1; i < calls.length; i++) {
          expect(Number(calls[i].inputOffset)).to.equal(
            Number(calls[i - 1].inputOffset) + calls[i].data.length,
          );
        }
      });
  });
});

// ---------------------------------------------------------------------------
// B. Overlay timing / collapse — driven through the real useEnqueuedInput hook
// ---------------------------------------------------------------------------

const OVERLAY_DELAY_MS = 500;

/** Harness that drives the hook deterministically — no real terminal, no RPC. */
function EnqueuedInputHarness() {
  const { enqueue, ack, model, visible } = useEnqueuedInput({
    delayMs: OVERLAY_DELAY_MS,
    maxItems: 40,
  });

  const typeHelloWorld = () => {
    for (const ch of "HELLO WORLD") {
      enqueue(new TextEncoder().encode(ch));
    }
  };

  return (
    <div>
      <button data-testid="hx-type" onClick={typeHelloWorld}>
        type
      </button>
      <button data-testid="hx-ack-3" onClick={() => ack(3)}>
        ack 3
      </button>
      <button data-testid="hx-ack-11" onClick={() => ack(11)}>
        ack 11
      </button>
      <EnqueuedInputOverlay model={model} visible={visible} />
    </div>
  );
}

describe("Enqueued-input overlay — ACK behavior", () => {
  // Only the reveal timer is faked. A bare `cy.clock()` fakes `requestIdleCallback` too, and a
  // faked one fires its callback without the deadline xterm reads (`timeRemaining`) — an idle
  // callback a wire-contract terminal left pending crosses into these tests and throws. The
  // overlay's 500ms rule is driven by `setTimeout`/`clearTimeout` alone (`useEnqueuedInput`).
  const clockForOverlayTests = () => cy.clock(undefined, ["setTimeout", "clearTimeout"]);

  it("shows the overlay only after 500ms with no ACK", () => {
    clockForOverlayTests();
    cy.mount(<EnqueuedInputHarness />);

    // When — type, then let less than the threshold pass
    byTestId("hx-type").click();
    cy.tick(OVERLAY_DELAY_MS - 1);
    byTestId(TEST_IDS.enqueuedInputOverlay).should("not.exist");

    // Then — crossing 500ms reveals the overlay with the un-acked text
    cy.tick(1);
    byTestId(TEST_IDS.enqueuedInputOverlay).should("exist");
    byTestId(TEST_IDS.enqueuedInputText).should("have.text", "HELLO WORLD");
  });

  it("collapses the overlay to the un-acked suffix when the server ACKs a prefix offset", () => {
    clockForOverlayTests();
    cy.mount(<EnqueuedInputHarness />);

    byTestId("hx-type").click();
    cy.tick(OVERLAY_DELAY_MS);
    byTestId(TEST_IDS.enqueuedInputText).should("have.text", "HELLO WORLD");

    // When — the server acks the first 3 bytes ("HEL")
    byTestId("hx-ack-3").click();

    // Then — the overlay collapses to what remains un-acked
    byTestId(TEST_IDS.enqueuedInputText).should("have.text", "LO WORLD");
  });

  it("hides the overlay once every byte is ACKed", () => {
    clockForOverlayTests();
    cy.mount(<EnqueuedInputHarness />);

    byTestId("hx-type").click();
    cy.tick(OVERLAY_DELAY_MS);
    byTestId(TEST_IDS.enqueuedInputOverlay).should("exist");

    // When — the server acks all 11 bytes
    byTestId("hx-ack-11").click();

    // Then
    byTestId(TEST_IDS.enqueuedInputOverlay).should("not.exist");
  });

  it("never shows the overlay when the ACK beats the 500ms threshold", () => {
    clockForOverlayTests();
    cy.mount(<EnqueuedInputHarness />);

    // When — the ack lands before the threshold elapses
    byTestId("hx-type").click();
    byTestId("hx-ack-11").click();
    cy.tick(OVERLAY_DELAY_MS);

    // Then — the overlay was never mounted
    byTestId(TEST_IDS.enqueuedInputOverlay).should("not.exist");
  });
});
