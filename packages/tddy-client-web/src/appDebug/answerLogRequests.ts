/**
 * How the page answers the log requests on its attach stream (`#app-debug` n2): `ReadLogs`,
 * `GetLogLevel` and `SetLogLevel`, answered from the window's `LogCapture` and `MaskControl`.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

import type { AnswerRequestRequest, WindowRequest } from "../gen/app_debug_pb";
import type { LogCapture } from "./logCapture";
import type { MaskControl } from "./maskControl";

/** Lines a `ReadLogs` with limit 0 returns. */
export const DEFAULT_READ_LIMIT = 200;

/** The `answer` of an `AnswerRequestRequest` for a log request, or `undefined` for a request this
 *  module does not answer (another node's). */
export function answerLogRequest(
  request: WindowRequest,
  capture: LogCapture,
  mask: MaskControl,
): AnswerRequestRequest["answer"] | undefined {
  void request;
  void capture;
  void mask;
  // TODO(logs): implement
  throw new Error("TODO(logs): implement answerLogRequest");
}
