import { expect, test } from "bun:test";
import { changedLines } from "./mutation/changed.ts";
import { described } from "./mutation/gaps.ts";
import { isInPart } from "./mutation/parts.ts";

test("only new lines of the plugins' code are changed", () => {
  const diff = `diff --git a/plugins/a.ts b/plugins/a.ts
--- a/plugins/a.ts
+++ b/plugins/a.ts
@@ -3 +3,3 @@ one
-old
+new
+new
+new
@@ -9,2 +11,0 @@
-gone
-gone
@@ -20 +20 @@
-old
+new
diff --git a/plugins/tests/a.test.ts b/plugins/tests/a.test.ts
--- a/plugins/tests/a.test.ts
+++ b/plugins/tests/a.test.ts
@@ -1 +1 @@
-old
+new
diff --git a/plugins/b.ts b/plugins/b.ts
--- a/plugins/b.ts
+++ /dev/null
@@ -1,2 +0,0 @@
-gone
-gone
`;
  const files = new Set(["plugins/a.ts", "plugins/b.ts"]);
  expect(changedLines(diff, files)).toEqual(["plugins/a.ts:3-5", "plugins/a.ts:20-20"]);
});

test("the parts have each change once", () => {
  const parts = ["0/3", "1/3", "2/3"];
  for (const id of ["0", "1", "2", "3", "10"])
    expect(parts.filter((part) => isInPart(id, part))).toHaveLength(1);
  expect(isInPart("10", "")).toBe(true);
});

test("a gap says where it is, and what was changed", () => {
  const gap = {
    id: "1",
    fileName: "a.ts",
    mutatorName: "BlockStatement",
    replacement: "{}",
    status: "Survived" as const,
    location: { start: { line: 2, column: 8 }, end: { line: 4, column: 2 } },
  };
  const text = "one\nif (a) {\n  b();\n} else c();\n";
  expect(described("a.ts", text, gap)).toBe("a.ts:2:8: BlockStatement: { b(); } -> {}");
});
