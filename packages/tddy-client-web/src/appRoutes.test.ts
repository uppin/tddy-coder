/**
 * A start's route (`#start-tab` 5/8): `/sessions/start/:taskId?host=<host>` opens the start's view
 * on the host that runs it, and is never read as a session's deep link.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

import { describe, expect, it } from "bun:test";
import { parseAppLocation } from "./appLocation";
import {
  isSessionsDrawerPath,
  parseSessionsDrawerSessionId,
  parseSessionsDrawerStart,
  sessionsDrawerPathForStart,
} from "./appRoutes";

const locationOf = (path: string) => parseAppLocation(`#${path}`);

describe("appRoutes — a start's route", () => {
  it("builds and parses a start's path with its host", () => {
    // Given
    const path = sessionsDrawerPathForStart("01J9 task/1", "build-box");

    // When
    const route = parseSessionsDrawerStart(locationOf(path));

    // Then
    expect({ path, route, drawer: isSessionsDrawerPath(locationOf(path).path) }).toEqual({
      path: "/sessions/start/01J9%20task%2F1?host=build-box",
      route: { taskId: "01J9 task/1", host: "build-box" },
      drawer: true,
    });
  });

  it("does not read a start's path as a session id", () => {
    // Given
    const location = locationOf(sessionsDrawerPathForStart("task-1", "build-box"));

    // When
    const sessionId = parseSessionsDrawerSessionId(location.path);

    // Then
    expect(sessionId).toBeNull();
  });

  it("reads no start from a start path without its host, nor from a session's path", () => {
    // When
    const withoutHost = parseSessionsDrawerStart(locationOf("/sessions/start/task-1"));
    const aSession = parseSessionsDrawerStart(locationOf("/sessions/s-1"));

    // Then
    expect([withoutHost, aSession]).toEqual([null, null]);
  });
});
