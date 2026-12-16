import { afterEach, expect, it } from "vitest";
import { readFileSync } from "node:fs";

// Vitest stubs CSS imports. Load the app stylesheet without changing the
// production build or adding Node types to the WebView project.
const css = readFileSync("src/style.css", "utf8");
const sheet = document.createElement("style");

// jsdom evaluates screen rules but has no Windows display preferences.
// Activate the chosen rules in source order for these cascade checks.
function styles(condition, markup) {
  sheet.textContent = css.replace(`@media (${condition})`, "@media screen");
  document.head.append(sheet);
  document.documentElement.dataset.theme = "High contrast";
  document.documentElement.dataset.size = "200";
  document.body.innerHTML = markup;
  return (selector) => getComputedStyle(document.querySelector(selector));
}

afterEach(() => {
  document.body.replaceChildren();
  sheet.remove();
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.size;
});

it("keeps the active page distinct from focus in forced colors", () => {
  const view = styles(
    "forced-colors: active",
    `<aside><button aria-current="page">Work</button><button>Inbox</button></aside>
     <button aria-pressed="true">Board</button><button disabled>Save</button>`,
  );
  document.querySelector("button").focus();
  expect(view("[aria-current]").borderStyle).toBe("double");
  expect(view("[aria-current]").outline).toMatch(/solid highlight/i);
  expect(view("[aria-pressed]").borderStyle).toBe("double");
  expect(view("aside button:last-child").borderStyle).toBe("solid");
  expect(view(":disabled").opacity).toBe("1");
});

it("reserves focus space without overlapping headers at 200% text", () => {
  const view = styles(
    "forced-colors: active",
    `<div class="onboard"></div><aside><button>Inbox <b>101</b></button></aside>
     <div class="content"><div class="bar"></div></div>
     <dialog open><header></header><input></dialog>`,
  );
  expect(view("aside button").flexWrap).toBe("wrap");
  for (const selector of [".onboard", ".bar", "dialog > header"])
    expect(view(selector).position).toBe("static");
  for (const selector of [".content", "dialog"])
    expect(parseFloat(view(selector).scrollPaddingTop)).toBe(0);
  expect(parseFloat(view("input").scrollMarginBlock)).toBeGreaterThanOrEqual(7);
});

it("enables button transitions only when motion is allowed", () => {
  const view = styles("prefers-reduced-motion: reduce", "<button>Run</button>");
  expect(view("button").transition).not.toContain("background");
  sheet.textContent = css.replace(
    "@media (prefers-reduced-motion: no-preference)",
    "@media screen",
  );
  expect(view("button").transition).toContain("background");
});
