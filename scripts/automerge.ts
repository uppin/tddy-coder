/**
 * Merges a pull request, or arms its auto-merge: what the comment `#automerge` asks for.
 *
 *   bun scripts/automerge.ts --repo <owner/name> --pr <number>
 *
 * It merges at once only when the last run of every required check on the current head succeeded. A check that was
 * skipped has not passed: a draft's checks are, and they stay the last ones of their name until the run that starts
 * when the draft is marked ready reaches them. GitHub's own rules, and `gh pr checks --required`, take them as passed.
 */
import { execFileSync } from "node:child_process";
import { parseArgs } from "node:util";

export type RequiredCheck = { context: string; integration_id?: number };
export type CheckRun = { id: number; name: string; status: string; conclusion: string | null; app: { id: number } };

/** Whether the last run of each required check, from the app it is required from, succeeded. */
export function allPassed(required: readonly RequiredCheck[], runs: readonly CheckRun[]): boolean {
  const lastOf = ({ context, integration_id }: RequiredCheck) =>
    runs
      .filter((run) => run.name === context && (!integration_id || run.app.id === integration_id))
      .reduce<CheckRun | undefined>((last, run) => (last && last.id > run.id ? last : run), undefined);
  return required.length > 0 && required.map(lastOf).every((run) => run?.status === "completed" && run.conclusion === "success");
}

/** Runs `gh` and gives back what it prints; throws with what it says on an error. */
export type Gh = (...args: string[]) => string;

type PullRequest = { id: string; state: string; headRefOid: string; baseRefName: string };

/** How GitHub refuses to queue a pull request that by its rules has nothing to wait for. */
const NOTHING_TO_WAIT_FOR = /is in (clean|unstable|has_hooks) status/i;

const ARM = `mutation($id: ID!, $head: GitObjectID!) {
  enablePullRequestAutoMerge(input: { pullRequestId: $id, mergeMethod: SQUASH, expectedHeadOid: $head }) { clientMutationId }
}`;

export async function automerge(gh: Gh, { repo, pr }: { repo: string; pr: string }, { attempts = 14, wait = () => Bun.sleep(15_000) } = {}): Promise<string> {
  for (let attempt = 1; ; attempt++) {
    // Read each time: a push in between has a head of its own, with checks of its own.
    const { id, state, headRefOid: head, baseRefName: base } = JSON.parse(
      gh("pr", "view", pr, "--repo", repo, "--json", "id,state,headRefOid,baseRefName"),
    ) as PullRequest;
    if (state !== "OPEN") return `#${pr} is ${state.toLowerCase()} already`;
    const required = JSON.parse(
      gh("api", `repos/${repo}/rules/branches/${base}`, "--jq", '[.[] | select(.type == "required_status_checks") | .parameters.required_status_checks[]]'),
    ) as RequiredCheck[];
    const runs = gh("api", "--paginate", `repos/${repo}/commits/${head}/check-runs?filter=all&per_page=100`, "--jq", ".check_runs[] | {id, name, status, conclusion, app: {id: .app.id}}")
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line) as CheckRun);

    if (allPassed(required, runs)) {
      gh("pr", "merge", pr, "--repo", repo, "--squash", "--match-head-commit", head);
      return `Merged #${pr}: the required checks had passed on ${head}`;
    }
    try {
      // Not `gh pr merge --auto`: that merges at once when GitHub sees nothing to wait for.
      gh("api", "graphql", "-f", `query=${ARM}`, "-f", `id=${id}`, "-f", `head=${head}`);
      return `Auto-merge armed for #${pr}; it merges when the required checks pass`;
    } catch (error) {
      const said = (error as Error).message;
      if (!NOTHING_TO_WAIT_FOR.test(said) || attempt >= attempts) throw error;
      console.log(`${head}: not every required check has passed, and GitHub does not wait for them yet; asking again`);
      await wait();
    }
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { repo: { type: "string" }, pr: { type: "string" } } });
  const { repo, pr } = values;
  if (!repo || !/^\d+$/.test(pr ?? "")) {
    console.error("usage: bun scripts/automerge.ts --repo <owner/name> --pr <number>");
    process.exit(2);
  }
  const gh: Gh = (...args) => {
    try {
      return execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    } catch (error) {
      throw new Error(`gh ${args.slice(0, 2).join(" ")}: ${String((error as { stderr?: unknown }).stderr ?? error).trim()}`);
    }
  };
  try {
    console.log(await automerge(gh, { repo, pr: pr as string }));
  } catch (error) {
    console.log(`::error::${(error as Error).message}`);
    process.exit(1);
  }
}
