import { execFileSync } from "node:child_process";

/**
 * One open issue tells that the VM tests (.github/workflows/vm-tests.yml) fail on master.
 *
 *   bun scripts/vm-nightly-issue.ts success|failure <commit> <url of the run>
 *
 * A failed run opens the issue, or adds a comment to it when it is open. A green run closes it. It is found by its title
 * and its author, the workflow's own account.
 */

export const TITLE = "The nightly VM tests fail on master";
const AUTHOR = "app/github-actions";

type Issue = { number: number; title: string; author: { login: string } };
type Gh = (args: string[]) => string;

export function track(result: string, { commit, url }: { commit: string; url: string }, gh: Gh): void {
  if (result !== "success" && result !== "failure") throw new Error(`vm-nightly-issue: the result is success or failure, not '${result}'`);
  const open = JSON.parse(gh(["issue", "list", "--state", "open", "--limit", "1000", "--json", "number,title,author"])) as Issue[];
  const issue = open.find(({ title, author }) => title === TITLE && author.login === AUTHOR);
  if (result === "success") {
    if (issue) gh(["issue", "close", String(issue.number), "--comment", `They passed on ${commit}: ${url}`]);
    return;
  }
  const failed = `They failed on ${commit}: ${url}`;
  if (issue) gh(["issue", "comment", String(issue.number), "--body", failed]);
  else gh(["issue", "create", "--title", TITLE, "--body", `${failed}\n\nThe next green run closes this issue. What the tests cover: docs/dev/guides/ci.md § VM tests.`]);
}

if (import.meta.main) {
  const [result, commit, url, ...rest] = process.argv.slice(2);
  if (!result || !commit || !url || rest.length > 0) {
    process.stderr.write("usage: bun scripts/vm-nightly-issue.ts success|failure <commit> <url of the run>\n");
    process.exit(2);
  }
  track(result, { commit, url }, (args) => execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] }));
}
