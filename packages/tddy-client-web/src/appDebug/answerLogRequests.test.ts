/**
 * Unit tests: the page answers log requests from its capture and mask (`#app-debug` n2).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

import { describe, it, expect } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { WindowRequestSchema } from "../gen/app_debug_pb";
import { answerLogRequest, DEFAULT_READ_LIMIT } from "./answerLogRequests";
import { createLogCapture } from "./logCapture";
import { createMaskControl } from "./maskControl";

function aCaptureWithLines(count: number) {
  const silent = (..._: unknown[]) => {};
  const page = {
    console: { debug: silent, log: silent, info: silent, warn: silent, error: silent },
    debug: { log: silent },
    now: () => 1_000,
  };
  const capture = createLogCapture(page);
  capture.start();
  for (let i = 0; i < count; i += 1) page.console.log(`line ${i}`);
  return capture;
}

const aMask = () => createMaskControl({ configured: () => "tddy:term:*", apply: () => {} });

describe("answering log requests", () => {
  it("answers ReadLogs with limit 0 with the default page and the next cursor", () => {
    // Given a capture holding more lines than one default page
    const capture = aCaptureWithLines(DEFAULT_READ_LIMIT + 5);

    // When a ReadLogs with no limit is answered
    const answer = answerLogRequest(
      create(WindowRequestSchema, { requestId: "r", body: { case: "readLogs", value: { cursor: 0n, limit: 0 } } }),
      capture,
      aMask(),
    );

    // Then it carries the default number of lines and the cursor after them
    expect(answer?.case).toBe("logLines");
    if (answer?.case !== "logLines") throw new Error("unreachable");
    expect(answer.value.lines.length).toBe(DEFAULT_READ_LIMIT);
    expect(answer.value.nextCursor).toBe(BigInt(DEFAULT_READ_LIMIT));
  });

  it("answers a foreign-namespace SetLogLevel with an error and keeps the mask", () => {
    // Given a window on its configured mask
    const mask = aMask();

    // When a SetLogLevel naming a foreign namespace is answered
    const answer = answerLogRequest(
      create(WindowRequestSchema, {
        requestId: "r",
        body: { case: "setLogLevel", value: { change: { case: "mask", value: "express:*" } } },
      }),
      aCaptureWithLines(0),
      mask,
    );

    // Then the answer is an error and the mask is unchanged
    expect(answer?.case).toBe("error");
    expect(mask.current()).toBe("tddy:term:*");
  });

  it("leaves a request it does not own unanswered", () => {
    // Given a request with no log body
    // When it is offered to the log answerer
    const answer = answerLogRequest(create(WindowRequestSchema, { requestId: "r" }), aCaptureWithLines(0), aMask());

    // Then the answerer declines it
    expect(answer).toBeUndefined();
  });
});
