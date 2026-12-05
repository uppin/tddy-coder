/**
 * How long the PR-Stack view waits before asking `QueryBranch` again, given how many polls in a row
 * answered exactly what the view already showed.
 *
 * Each `QueryBranch` costs the daemon a session scan, a git comparison on its blocking lane and a PR
 * lookup — a desktop window left open on a three-branch stack polled every five seconds overnight:
 * ~2,200 lookups an hour, 29k blocking-lane refusals and an 81 MB daemon log, with nobody at the
 * machine. A stack nobody is changing must not cost that.
 */

/** Interval (ms) between `QueryBranch` polls while the answers keep changing. */
export const POLL_INTERVAL_MS = 5000;

/**
 * The wait after a poll that found nothing new, given how many consecutive polls came back
 * unchanged: the base interval below three unchanged answers, then 15 s from the third, 30 s from
 * the sixth, and never more than a minute. A changed answer resets the count, so the view is back
 * to the base interval as soon as something moves.
 */
export function nextQueryBranchDelayMs(unchangedPolls: number): number {
  if (unchangedPolls >= 12) return 60_000;
  if (unchangedPolls >= 6) return 30_000;
  if (unchangedPolls >= 3) return 15_000;
  return POLL_INTERVAL_MS;
}

/**
 * At most this many `QueryBranch` calls are in flight at once. The daemon runs every leg of every
 * query on one blocking lane of four permits and refuses — rather than queues — whatever does not
 * fit, so a ten-branch round fired all at once is mostly refusals.
 */
export const QUERY_BRANCH_MAX_IN_FLIGHT = 4;

/** One branch's outcome in a poll round, as the pacing sees it. */
export type RoundAnswer =
  | { kind: "answered"; fingerprint: string }
  | { kind: "refused" }
  | { kind: "failed" };

/** What the pacing remembers between rounds: each branch's last answered fingerprint, by position. */
export interface PollPace {
  slots: ReadonlyArray<string | undefined>;
  unchangedPolls: number;
}

export const FIRST_POLL_PACE: PollPace = { slots: [], unchangedPolls: 0 };

/**
 * The pace after a round. A refused or failed branch keeps its last answer, so it never reads as a
 * change; a round in which the daemon refused anything counts as unchanged whatever else moved —
 * a busy lane is told to slow down, not to try again in five seconds.
 */
export function paceAfterRound(previous: PollPace, answers: ReadonlyArray<RoundAnswer>): PollPace {
  const slots = answers.map((a, i) => (a.kind === "answered" ? a.fingerprint : previous.slots[i]));
  const changed = answers.some(
    (a, i) => a.kind === "answered" && a.fingerprint !== previous.slots[i],
  );
  const refusedAny = answers.some((a) => a.kind === "refused");
  return {
    slots,
    unchangedPolls: refusedAny || !changed ? previous.unchangedPolls + 1 : 0,
  };
}

/** `run` over `items`, never more than `limit` at once, answers in `items`' order. */
export async function mapInFlightCapped<T, U>(
  items: ReadonlyArray<T>,
  limit: number,
  run: (item: T) => Promise<U>,
): Promise<U[]> {
  const answers = new Array<U>(items.length);
  let nextIndex = 0;
  const workers = Array.from({ length: Math.min(limit, items.length) }, async () => {
    for (;;) {
      const i = nextIndex++;
      if (i >= items.length) return;
      answers[i] = await run(items[i]);
    }
  });
  await Promise.all(workers);
  return answers;
}
