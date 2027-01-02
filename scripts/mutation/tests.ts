// The programs with the tests that run md-export.
import { join } from "node:path";
import { $ } from "bun";

const root = join(import.meta.dirname, "../..");
// Not those that need a container, a terminal or much time.
const suites = ["cases", "designs", "job_outputs", "layout", "pictures", "plugins_install", "qr"];

/** Builds them, and says where each is. */
export const builtTests = async () => {
  const names = suites.flatMap((name) => ["--test", name]);
  const built =
    await $`cargo test --locked --package md-export-tests ${names} --no-run --message-format=json`
      .cwd(root)
      .quiet();
  const programs = built.stdout
    .toString()
    .split("\n")
    .flatMap((line) => {
      const { name, path } =
        /"name":"(?<name>\w+)".*"executable":"(?<path>[^"]+)"/.exec(line)?.groups ?? {};
      return name && path ? [[name, path] as const] : [];
    });
  if (programs.length !== suites.length) throw new Error("the tests were not built");
  return Object.fromEntries(programs);
};
