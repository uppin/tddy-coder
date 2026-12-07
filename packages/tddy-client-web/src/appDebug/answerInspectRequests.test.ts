/**
 * Unit tests: the page answers inspect requests from its readers and its document (`#app-debug`
 * n4).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

import { describe, it, expect, beforeEach } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { registerDebugStateReader, DEBUG_STATE_CAP, DEBUG_STATE_TRUNCATION_MARKER } from "tddy-react-commons/debug";
import { WindowRequestSchema } from "../gen/app_debug_pb";
import { answerInspectRequest } from "./answerInspectRequests";

beforeEach(() => {
  document.body.innerHTML = "";
});

/** A `ReadState` request for `name` — an empty name lists the readers. */
const aReadState = (name: string) =>
  create(WindowRequestSchema, { requestId: "r", body: { case: "readState", value: { name } } });

describe("answering inspect requests", () => {
  it("answers a nameless ReadState with the registered readers, sorted", () => {
    // Given two state readers registered, the second alphabetically first
    const unregisterRuntime = registerDebugStateReader("sessions.runtime", () => ({ attached: 2 }));
    const unregisterActivity = registerDebugStateReader("agent.activity", () => ({ count: 3 }));

    // When a nameless ReadState is answered
    const answer = answerInspectRequest(aReadState(""), document);

    unregisterRuntime();
    unregisterActivity();

    // Then the answer lists every registered reader, sorted
    expect(answer?.case).toBe("stateReaders");
    if (answer?.case !== "stateReaders") throw new Error("unreachable");
    expect([...answer.value.names]).toEqual(["agent.activity", "sessions.runtime"]);
  });

  it("answers a named ReadState with the reader's JSON, capped at the page's cap", () => {
    // Given a reader whose value is larger than the cap
    const unregister = registerDebugStateReader("sessions.runtime", () => ({ blob: "x".repeat(DEBUG_STATE_CAP) }));

    // When its ReadState is answered
    const answer = answerInspectRequest(aReadState("sessions.runtime"), document);

    unregister();

    // Then the answer carries the name, the JSON cut at the cap and marked, and the truncation flag
    expect(answer?.case).toBe("stateValue");
    if (answer?.case !== "stateValue") throw new Error("unreachable");
    expect(answer.value.name).toBe("sessions.runtime");
    expect(answer.value.truncated).toBe(true);
    expect(answer.value.json.length).toBe(DEBUG_STATE_CAP + DEBUG_STATE_TRUNCATION_MARKER.length);
    expect(answer.value.json.endsWith(DEBUG_STATE_TRUNCATION_MARKER)).toBe(true);
  });

  it("answers a ReadState for an unregistered name with an error", () => {
    // Given a page with no reader registered under the name asked
    // When that ReadState is answered
    const answer = answerInspectRequest(aReadState("auth.tokens"), document);

    // Then the answer is an error naming the missing reader
    expect(answer?.case).toBe("error");
    if (answer?.case !== "error") throw new Error("unreachable");
    expect(answer.value).toBe("no state reader named auth.tokens is registered");
  });

  it("answers a QueryDom with the document's matches, as queryDom finds them", () => {
    // Given a page with one drawer item
    document.body.innerHTML =
      `<nav id="drawer"><a id="item-1" class="drawer-item" href="/s/1" style="display: block">Fix the drawer</a></nav>`;

    // When a QueryDom for its items is answered
    const answer = answerInspectRequest(
      create(WindowRequestSchema, {
        requestId: "r",
        body: {
          case: "queryDom",
          value: { selector: ".drawer-item", root: "", limit: 0, styles: ["display"] },
        },
      }),
      document,
    );

    // Then the answer is the element report queryDom produced, on the wire
    expect(answer?.case).toBe("domMatches");
    if (answer?.case !== "domMatches") throw new Error("unreachable");
    expect(answer.value.total).toBe(1);
    const [item] = answer.value.elements;
    expect(item.tag).toBe("a");
    expect(item.id).toBe("item-1");
    expect([...item.classes]).toEqual(["drawer-item"]);
    expect(item.attributes.href).toBe("/s/1");
    expect(item.text).toBe("Fix the drawer");
    expect(item.visible).toBe(true);
    expect(item.styles.display).toBe("block");
    // Box values are engine-dependent (happy-dom reports zeros), so only the type is asserted.
    expect(item.box?.width).toBeTypeOf("number");
  });

  it("leaves a request it does not own unanswered", () => {
    // Given a request with no inspect body
    // When it is offered to the inspect answerer
    const answer = answerInspectRequest(create(WindowRequestSchema, { requestId: "r" }), document);

    // Then the answerer declines it
    expect(answer).toBeUndefined();
  });
});
