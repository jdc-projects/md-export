import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";

const folder = mkdtempSync(join(tmpdir(), "tested-run-"));
const write = (name: string, text: string) =>
  writeFileSync(join(folder, name), text, { mode: 0o755 });

beforeAll(() => {
  write("git", "#!/bin/sh\ncase $2 in HEAD) echo tagged ;; *) echo tree ;; esac\n");
  // GitHub may record a merge only after a while.
  write(
    "sleep",
    `#!/bin/sh\n[ ! -f "${folder}/later" ] || mv "${folder}/later" "${folder}/pulls"\n`,
  );
  // Answers from files, named by the last parts of the address.
  write(
    "gh",
    `#!/bin/sh
case $2 in
  */commits/tagged/pulls) file=pulls ;;
  */git/commits/last) file=commit ;;
  *'/release.yml/runs?event=pull_request&status=success&head_sha=last') file=runs ;;
  *'/runs/7/artifacts?name=release') file=artifacts ;;
  *) echo "unexpected: $2" >&2; exit 1 ;;
esac
exec jq --raw-output "$4" "${folder}/$file"
`,
  );
});

afterAll(() => rmSync(folder, { recursive: true }));

type Given = {
  merge?: string;
  merged?: string | null;
  from?: string;
  tree?: string;
  runFrom?: string;
  artifacts?: Array<{ expired: boolean }>;
  runs?: Array<{ id: number }>;
  started?: string;
  broken?: string;
  late?: boolean;
};
function find({
  merge = "tagged",
  merged = "2026-01-02T00:00:00Z",
  from = "us/it",
  tree = "tree",
  ...run
}: Given) {
  const { runFrom = "us/it", artifacts = [{ expired: false }], runs = [{ id: 7 }] } = run;
  const created_at = run.started ?? "2026-01-01T00:00:00Z";
  const head = { sha: "last", repo: { full_name: from } };
  if (run.late) write("pulls", "[]");
  write(
    run.late ? "later" : "pulls",
    JSON.stringify([{ merge_commit_sha: merge, merged_at: merged, head }]),
  );
  write("commit", JSON.stringify({ tree: { sha: tree } }));
  const workflow_runs = runs.map((one) => ({
    ...one,
    created_at,
    head_repository: { full_name: runFrom },
  }));
  write("runs", JSON.stringify({ workflow_runs }));
  write("artifacts", JSON.stringify({ artifacts }));
  if (run.broken) rmSync(join(folder, run.broken));
  const PATH = [folder, process.env.PATH].join(delimiter);
  const env = { ...process.env, PATH, GH_REPO: "us/it" };
  const found = Bun.spawnSync(["sh", join(import.meta.dirname, "tested-run.sh")], { env });
  expect(found.stderr.toString()).not.toContain("unexpected");
  return { code: found.exitCode, out: found.stdout.toString() };
}

// Only the Release workflow uses it, on Linux.
test.skipIf(process.platform === "win32")("finds the run that tested the same code", () => {
  expect(find({})).toEqual({ code: 0, out: "run=7\n" });
  expect(find({ runs: [{ id: 7 }, { id: 7 }] })).toEqual({ code: 0, out: "run=7\n" });
});

test.skipIf(process.platform === "win32")("waits for GitHub to record the merge", () => {
  expect(find({ late: true })).toEqual({ code: 0, out: "run=7\n" });
});

test.skipIf(process.platform === "win32").each(["pulls", "commit", "runs", "artifacts"])(
  "stops if GitHub does not answer with its %s",
  (broken) => {
    const { code, out } = find({ broken });
    expect(code).not.toBe(0);
    expect(out).toBe("");
  },
);

test.skipIf(process.platform === "win32").each<[string, Given]>([
  ["another commit", { merge: "other" }],
  ["an unmerged pull request", { merged: null }],
  ["a fork", { from: "them/it" }],
  ["a fork's run", { runFrom: "them/it" }],
  ["other code", { tree: "other" }],
  ["no run that passed", { runs: [] }],
  ["a run started since the merge", { started: "2026-01-03T00:00:00Z" }],
  ["expired archives", { artifacts: [{ expired: true }] }],
  ["two sets of archives", { artifacts: [{ expired: false }, { expired: false }] }],
])("finds nothing for %s", (_, given) => {
  expect(find(given)).toEqual({ code: 0, out: "" });
});
