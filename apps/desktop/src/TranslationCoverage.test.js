// @vitest-environment node
import { readdirSync, readFileSync } from "node:fs";
import ts from "typescript";
import { expect, it } from "vitest";

// Inspect the UI sources, including rarely displayed recovery panels. Runtime
// data such as user content, provider names and protocol examples stay intact.
function source(file) {
  return ts.createSourceFile(
    file,
    readFileSync("src/" + file, "utf8"),
    ts.ScriptTarget.Latest,
    true,
  );
}

function visit(node, inspect) {
  inspect(node);
  ts.forEachChild(node, (child) => visit(child, inspect));
}

function register(keys, columns) {
  if (columns.length !== 3 || columns.some((v) => !v.trim()))
    throw new Error(
      "Missing German or Vietnamese translation for " + columns[0],
    );
  if (keys.has(columns[0]))
    throw new Error("Duplicate translation for " + columns[0]);
  keys.add(columns[0]);
}

function sharedKeys() {
  const keys = new Set();
  visit(source("i18n.ts"), (node) => {
    if (ts.isNoSubstitutionTemplateLiteral(node) && node.text.includes("|"))
      for (const row of node.text.trim().split("\n"))
        register(keys, row.split("|"));
  });
  return keys;
}

function localKeys(tree) {
  const keys = new Set();
  visit(tree, (node) => {
    if (
      ts.isPropertyAssignment(node) &&
      ts.isArrayLiteralExpression(node.initializer) &&
      node.initializer.elements.every(ts.isStringLiteralLike) &&
      ts.isObjectLiteralExpression(node.parent) &&
      (ts.isVariableDeclaration(node.parent.parent) ||
        ts.isAsExpression(node.parent.parent))
    ) {
      register(keys, [
        node.name.text,
        ...node.initializer.elements.map((n) => n.text),
      ]);
    }
  });
  return keys;
}

// Product names, keyboard hints, units and exact wire data are intentionally
// shown verbatim. The Git preview must display the actual commit message.
const verbatim = new Set([
  "Agent Desk",
  "by Corely",
  "GitHub",
  "CLI",
  "agentdesk",
  "UTC",
  "UTC ·",
  "UTF-8 ·",
  "/2048 B",
  "· Resolve ticket #",
  "· SKILL.md",
  "· .adskill",
  "native-",
  ".exe",
  "· Alt 1",
  "· Alt 2",
  "· Alt 3",
  "· Esc",
  "(24 h) ·",
  "AgentDesk/team/",
  "team-",
  ".pem",
  "https://127.0.0.1:39147 · v1",
  "v",
  "· v",
  "→ v",
]);

it("covers dynamic labels from generated desktop contracts in both locales", () => {
  const shared = sharedKeys();
  const types = new Map([
    ["RuntimeMode", shared],
    ["AttemptOutcome", shared],
    ["FlowStatus", shared],
    ["StepWhen", shared],
    ["StepStatus", shared],
    ["PostStatus", shared],
    ["PermissionCapability", shared],
    ["PermissionScope", shared],
    ["StepAutomation", localKeys(source("Planning.tsx"))],
    ["GitTicketStatus", localKeys(source("Engineering.tsx"))],
    ["GitChangeKind", localKeys(source("Engineering.tsx"))],
    ["McpStatus", localKeys(source("Mcp.tsx"))],
  ]);
  visit(source("generated.ts"), (node) => {
    if (!ts.isTypeAliasDeclaration(node)) return;
    const name = node.name.text;
    const labels = types.get(name);
    if (!labels) return;
    for (const type of node.type.types) {
      const value = type.literal.text;
      // Permissions renders scope nouns in title case. Lowercase keys
      // include unrelated activity log actions such as "task".
      const key =
        name === "PermissionScope"
          ? value[0].toUpperCase() + value.slice(1)
          : value;
      expect(labels.has(key) || shared.has(key), name + " " + key).toBe(true);
    }
    types.delete(name);
  });
  expect([...types.keys()]).toEqual([]);
  for (const action of ["spend-reconcile", "evaluate-skill"])
    expect(shared.has(action), action).toBe(true);
});

it("translates literal UI text, labels, hints and form options in both locales", () => {
  const shared = sharedKeys();
  const missing = [];
  const files = readdirSync("src").filter(
    (name) =>
      /\.tsx?$/.test(name) &&
      !name.includes(".test.") &&
      !["generated.ts", "fixtures.ts", "i18n.ts"].includes(name),
  );
  for (const file of files) {
    const tree = source(file);
    const local = localKeys(tree);
    function check(node) {
      if (!node) return;
      if (ts.isJsxExpression(node)) return check(node.expression);
      if (ts.isConditionalExpression(node)) {
        check(node.whenTrue);
        check(node.whenFalse);
      } else if (ts.isArrayLiteralExpression(node)) {
        node.elements.forEach(check);
      } else if (ts.isStringLiteralLike(node) || ts.isJsxText(node)) {
        const key = node.text.trim();
        if (!key || ["Git", ".adskill", "SKILL.md", "—"].includes(key)) return;
        if (!shared.has(key) && !local.has(key)) {
          const { line } = tree.getLineAndCharacterOfPosition(node.getStart());
          missing.push(file + ":" + (line + 1) + " " + key);
        }
      }
    }
    visit(tree, (node) => {
      if (
        ts.isJsxText(node) &&
        node.parent.openingElement?.tagName.getText() !== "Badge"
      ) {
        const text = node.text.replaceAll("&nbsp;", " ").trim();
        if (/\p{L}/u.test(text) && !verbatim.has(text))
          missing.push(file + " untranslated JSX " + text);
      }
      if (
        ts.isCallExpression(node) &&
        ["t", "common", "eventText"].includes(node.expression.getText())
      )
        check(node.arguments[0]);
      if (
        ts.isJsxAttribute(node) &&
        ["title", "label", "hint", "aria-label", "alt", "options"].includes(
          node.name.getText(),
        )
      )
        check(node.initializer);
      if (
        ts.isJsxElement(node) &&
        node.openingElement.tagName.getText() === "Badge"
      )
        node.children.forEach(check);
      if (
        ["api.ts", "workspace.ts"].includes(file) &&
        ts.isNewExpression(node) &&
        node.expression.getText() === "Error"
      )
        check(node.arguments?.[0]);
    });
  }
  expect(missing).toEqual([]);
});
