/**
 * Tests: read-only CSS/DOM queries in a dashboard window (`#app-debug` n4, decision D7, threat T9).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

import { describe, it, expect, beforeEach } from "bun:test";
import { DOM_TEXT_EXCERPT, MAX_DOM_LIMIT, queryDom, REDACTED } from "./domQuery";

beforeEach(() => {
  document.body.innerHTML = "";
});

function aPage(html: string): Document {
  document.body.innerHTML = html;
  return document;
}

describe("CSS/DOM queries (acceptance)", () => {
  it("returns tag, classes, box and the requested computed styles", () => {
    // Given a page with a styled drawer item
    const page = aPage(
      `<nav id="drawer"><a id="item-1" class="drawer-item active" href="/s/1" style="color: rgb(255, 0, 0); display: block">Fix the drawer</a></nav>`,
    );

    // When it is queried for drawer items with two style properties
    const result = queryDom(page, { selector: ".drawer-item", styles: ["color", "display"] });

    // Then the one match is described, with exactly the styles asked for
    expect(result.total).toBe(1);
    const [item] = result.elements;
    expect(item.tag).toBe("a");
    expect(item.id).toBe("item-1");
    expect(item.classes).toEqual(["drawer-item", "active"]);
    expect(item.attributes.href).toBe("/s/1");
    expect(item.text).toBe("Fix the drawer");
    expect(Object.keys(item.box).sort()).toEqual(["height", "width", "x", "y"]);
    expect(item.styles).toEqual({ color: "rgb(255, 0, 0)", display: "block" });
  });

  it("redacts a password input's value and a data-debug-redact subtree", () => {
    // Given a form with a password and a redacted panel
    const page = aPage(
      `<form><input id="pw" type="password" value="hunter2"><input id="user" type="text" value="operator"></form>` +
        `<section data-debug-redact><p class="secret">vault key 1234</p></section>`,
    );

    // When the inputs and the panel's paragraph are queried
    const inputs = queryDom(page, { selector: "input" });
    const secret = queryDom(page, { selector: ".secret" });

    // Then the password's value and the panel's text are redacted, and the ordinary input is not
    expect(inputs.elements.map((input) => input.attributes.value)).toEqual([REDACTED, "operator"]);
    expect(secret.elements[0].text).toBe("");
    expect(JSON.stringify(secret)).not.toContain("1234");
  });

  it("caps results at the requested limit and reports the total match count", () => {
    // Given 60 rows
    const page = aPage(Array.from({ length: 60 }, (_, i) => `<div class="row">row ${i}</div>`).join(""));

    // When queried with limit 5, and with a limit above the maximum
    const five = queryDom(page, { selector: ".row", limit: 5 });
    const tooMany = queryDom(page, { selector: ".row", limit: 500 });

    // Then the total is every match, and the elements stop at the limit (and at the maximum)
    expect([five.total, five.elements.length]).toEqual([60, 5]);
    expect([tooMany.total, tooMany.elements.length]).toEqual([60, MAX_DOM_LIMIT]);
  });
});

describe("CSS/DOM queries (unit)", () => {
  it("queries inside the first match of the root selector only", () => {
    // Given two lists
    const page = aPage(`<ul id="a"><li>a1</li><li>a2</li></ul><ul id="b"><li>b1</li></ul>`);

    // When the items are queried inside the second list
    const result = queryDom(page, { selector: "li", root: "#b" });

    // Then only its item is reported
    expect(result.elements.map((item) => item.text)).toEqual(["b1"]);
  });

  it("cuts a long text to the excerpt length", () => {
    // Given an element with a long text
    const page = aPage(`<p class="long">${"x".repeat(DOM_TEXT_EXCERPT + 50)}</p>`);

    // When it is queried
    const [long] = queryDom(page, { selector: ".long" }).elements;

    // Then its text stops at the excerpt length
    expect(long.text.length).toBe(DOM_TEXT_EXCERPT);
  });

  it("throws a SyntaxError for an invalid selector and changes nothing", () => {
    // Given a page
    const page = aPage(`<div class="row">row</div>`);
    const before = page.body.innerHTML;

    // When an invalid selector is queried
    // Then it throws, and the page is untouched
    expect(() => queryDom(page, { selector: "div[" })).toThrow(SyntaxError);
    expect(page.body.innerHTML).toBe(before);
  });
});
