/**
 * How the page answers the log requests on its attach stream (`#app-debug` n2): `ReadLogs`,
 * `GetLogLevel` and `SetLogLevel`, answered from the window's `LogCapture` and `MaskControl`.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

import { create } from "@bufbuild/protobuf";
import type { AnswerRequestRequest, SetLogLevel, WindowRequest } from "../gen/app_debug_pb";
import { LogLinesSchema, LogLineSchema, LogLevelSchema } from "../gen/app_debug_pb";
import type { LogCapture } from "./logCapture";
import type { MaskControl } from "./maskControl";
import { ForeignNamespaceError } from "./maskControl";

/** Lines a `ReadLogs` with limit 0 returns. */
export const DEFAULT_READ_LIMIT = 200;

/** The `answer` of an `AnswerRequestRequest` for a log request, or `undefined` for a request this
 *  module does not answer (another node's). */
export function answerLogRequest(
  request: WindowRequest,
  capture: LogCapture,
  mask: MaskControl,
): AnswerRequestRequest["answer"] | undefined {
  switch (request.body.case) {
    case "readLogs": {
      const read = request.body.value;
      const page = capture.read(
        Number(read.cursor),
        read.limit === 0 ? DEFAULT_READ_LIMIT : read.limit,
      );
      return {
        case: "logLines",
        value: create(LogLinesSchema, {
          lines: page.lines.map(asLogLine),
          nextCursor: BigInt(page.nextCursor),
        }),
      };
    }
    case "getLogLevel":
      return {
        case: "logLevel",
        value: theLogLevel(mask, capture),
      };
    case "setLogLevel":
      return answerSetLogLevel(request.body.value, capture, mask);
    default:
      // Another node's request, or none at all: not this module's to answer.
      return undefined;
  }
}

function answerSetLogLevel(
  set: SetLogLevel,
  capture: LogCapture,
  mask: MaskControl,
): AnswerRequestRequest["answer"] {
  switch (set.change.case) {
    case "mask":
      try {
        mask.set(set.change.value);
      } catch (error) {
        if (error instanceof ForeignNamespaceError) {
          return { case: "error", value: error.message };
        }
        throw error;
      }
      return { case: "logLevel", value: theLogLevel(mask, capture) };
    case "reset":
      mask.reset();
      return { case: "logLevel", value: theLogLevel(mask, capture) };
    default:
      // The daemon always sends a mask or a reset; a change-less request cannot be acted on.
      return { case: "error", value: "the SetLogLevel request carries no mask and no reset" };
  }
}

/** The mask and the namespaces the window has seen, as a `GetLogLevel` or `SetLogLevel` answer. */
function theLogLevel(mask: MaskControl, capture: LogCapture) {
  return create(LogLevelSchema, {
    mask: mask.current(),
    namespacesSeen: [...capture.namespacesSeen()],
  });
}

/** A captured line as the wire carries it — the counters are `bigint`s there. */
function asLogLine(line: {
  seq: number;
  atUnixMs: number;
  level: string;
  namespace: string;
  text: string;
}) {
  return create(LogLineSchema, {
    seq: BigInt(line.seq),
    atUnixMs: BigInt(line.atUnixMs),
    level: line.level,
    namespace: line.namespace,
    text: line.text,
  });
}
