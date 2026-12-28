import { describe, it, test } from "bun:test";
import { format } from "node:util";

/**
 * `test.each` and `describe.each`, declared here instead of by bun. The root bunfig.toml preloads this file.
 *
 * bun 1.3.11 keeps the arguments of a row where its garbage collector does not see them. Once in a few hundred runs of
 * a file a test gets a random number in place of its argument. Here every row is held by the function of its own test.
 * TODO: delete this file once bun is upgraded to a version whose own `each` keeps them. To force the loss, run a table of
 * nested arrays with BUN_JSC_slowPathAllocsBetweenGCs=5.
 */

type Body = (...row: unknown[]) => unknown;
type Add = (name: string, body: () => unknown, options?: unknown) => void;

/**
 * The name of a row's test. `$key` is a field of a row that is one object, each `%s`, `%j`, `%p`, … the next value of
 * the row, and `%%` a percent sign.
 */
function nameOf(template: string, row: readonly unknown[]): string {
  const values = [...row];
  const [fields] = row;
  const named = template.replace(/\$(\w+)/g, (placeholder, key) =>
    row.length === 1 && typeof fields === "object" && fields !== null && key in fields ? String((fields as Record<string, unknown>)[key]) : placeholder,
  );
  return named.replace(/%([sdifjopO%])/g, (placeholder, kind) => {
    if (kind === "%") return "%";
    if (values.length === 0) return placeholder;
    const value = values.shift();
    return kind === "p" ? Bun.inspect(value) : format(placeholder, value);
  });
}

/** `each` for `add`, which declares one test or one group. */
export const eachOf = (add: Add) => (table: readonly unknown[]) => (template: string, body: Body, options?: unknown) => {
  for (const entry of table) {
    const row = Array.isArray(entry) ? entry : [entry];
    add(nameOf(template, row), () => body(...row), options);
  }
};

for (const kind of [describe, it, test]) {
  kind.each = eachOf(kind as unknown as Add) as unknown as typeof kind.each;
}
