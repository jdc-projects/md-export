import { expect, test } from "bun:test";
import { changedLines } from "./mutation/changed.ts";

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
