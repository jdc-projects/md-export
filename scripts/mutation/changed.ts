/** The new lines of each of the `files` in a diff without context, such as `plugins/a.ts:3-5`. */
export const changedLines = (diff: string, files: ReadonlySet<string>) => {
  let file = "";
  return diff.split("\n").flatMap((line) => {
    if (line.startsWith("+++ ")) file = line.slice("+++ b/".length);
    const hunk = /^@@ -\S+ \+(\d+)(?:,(\d+))? @@/.exec(line);
    if (!hunk || !files.has(file)) return [];
    const from = Number(hunk[1]);
    const count = Number(hunk[2] ?? 1);
    return count ? [`${file}:${from}-${from + count - 1}`] : [];
  });
};
