import { describe, expect, it } from "bun:test";
import {
  FIRST_POLL_PACE,
  mapInFlightCapped,
  nextQueryBranchDelayMs,
  paceAfterRound,
  POLL_INTERVAL_MS,
  QUERY_BRANCH_MAX_IN_FLIGHT,
  type PollPace,
  type RoundAnswer,
} from "./queryBranchPacing";

/**
 * How long the PR-Stack view waits before asking `QueryBranch` again, given how many polls in a row
 * answered exactly what the view already showed. A stack nobody is changing must not cost the daemon
 * a lookup per branch every five seconds for hours.
 */
describe("nextQueryBranchDelayMs", () => {
  it("polls at the base interval while answers keep changing", () => {
    expect(nextQueryBranchDelayMs(0)).toBe(POLL_INTERVAL_MS);
  });

  it("stays at the base interval for the first few unchanged answers", () => {
    expect(nextQueryBranchDelayMs(2)).toBe(POLL_INTERVAL_MS);
  });

  it("backs off once the stack has been quiet for a while", () => {
    expect(nextQueryBranchDelayMs(3)).toBe(15_000);
    expect(nextQueryBranchDelayMs(6)).toBe(30_000);
  });

  it("never waits longer than a minute", () => {
    expect(nextQueryBranchDelayMs(12)).toBe(60_000);
    expect(nextQueryBranchDelayMs(10_000)).toBe(60_000);
  });
});

/**
 * How the PR-Stack poll paces itself when the daemon's `QueryBranch` lane is busy. The 2026-12-04
 * Desktop log held 6.2k refusals: every round fired one call per branch at once, a refusal entered
 * the round's fingerprint, and refusals that differed from round to round reset the backoff — so a
 * busy stack stayed at the five-second rate that made it busy.
 */

const answered = (fingerprint: string): RoundAnswer => ({ kind: "answered", fingerprint });
const refused: RoundAnswer = { kind: "refused" };

const aPaceAfter = (...rounds: RoundAnswer[][]): PollPace =>
  rounds.reduce((pace, round) => paceAfterRound(pace, round), FIRST_POLL_PACE);

describe("paceAfterRound", () => {
  it("counts rounds that differ only by which branches were refused as unchanged", () => {
    // Given a two-branch stack that answered once
    const settled = aPaceAfter([answered("feature-a@1"), answered("feature-b@1")]);

    // When the lane refuses a different branch in each of the next two rounds
    const pace = [
      [answered("feature-a@1"), refused],
      [refused, answered("feature-b@1")],
    ].reduce((p, round) => paceAfterRound(p, round), settled);

    // Then
    expect(pace.unchangedPolls).toBe(2);
  });

  it("advances the backoff for a round with a refusal even when another branch changed", () => {
    // Given a stack that has been unchanged for three rounds
    const quiet = aPaceAfter(
      [answered("feature-a@1"), answered("feature-b@1")],
      [answered("feature-a@1"), answered("feature-b@1")],
      [answered("feature-a@1"), answered("feature-b@1")],
      [answered("feature-a@1"), answered("feature-b@1")],
    );

    // When one branch moves while the lane refuses the other
    const pace = paceAfterRound(quiet, [answered("feature-a@2"), refused]);

    // Then
    expect(pace.unchangedPolls).toBe(quiet.unchangedPolls + 1);
  });

  it("resets the backoff when a branch changes and nothing was refused", () => {
    // Given a quiet stack
    const quiet = aPaceAfter(
      [answered("feature-a@1"), answered("feature-b@1")],
      [answered("feature-a@1"), answered("feature-b@1")],
    );

    // When
    const pace = paceAfterRound(quiet, [answered("feature-a@2"), answered("feature-b@1")]);

    // Then
    expect(pace.unchangedPolls).toBe(0);
  });
});

describe("mapInFlightCapped", () => {
  it("never has more than four QueryBranch calls in flight for a ten-branch stack", async () => {
    // Given
    const branches = Array.from({ length: 10 }, (_, i) => `feature/node-${i}`);
    let inFlight = 0;
    let mostInFlight = 0;
    const aQuery = async (branch: string): Promise<string> => {
      inFlight += 1;
      mostInFlight = Math.max(mostInFlight, inFlight);
      await new Promise((resolve) => setTimeout(resolve, 5));
      inFlight -= 1;
      return `${branch}:resolved`;
    };

    // When
    const answers = await mapInFlightCapped(branches, QUERY_BRANCH_MAX_IN_FLIGHT, aQuery);

    // Then
    expect({ mostInFlight, answers }).toEqual({
      mostInFlight: 4,
      answers: branches.map((b) => `${b}:resolved`),
    });
  });
});
