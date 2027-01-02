// Mutation tests for the plugins in TypeScript: see docs/specs/testing/strategy.md.
import { join } from "node:path";
import type { PartialStrykerOptions } from "@stryker-mutator/api/core";

const root = join(import.meta.dirname, "../..");

export default {
  plugins: [join(import.meta.dirname, "runner.ts")],
  testRunner: "md-export",
  coverageAnalysis: "perTest",
  mutate: ["plugins/**/*.ts", "!plugins/**/tests/**", "!**/*.d.*"],
  // What the copy with the changes needs. All else is used from here.
  ignorePatterns: ["**", "!plugins/**"],
  buildCommand: `bun ${join(import.meta.dirname, "build.ts")}`,
  tempDirName: "target/stryker",
  cleanTempDir: "always", // also after a failure, as the check of links would look in it
  symlinkNodeModules: false,
  disableTypeChecks: false,
  reporters: ["gaps", "json"],
  jsonReporter: { fileName: join(root, "target/mutation/report.json") },
  allowConsoleColors: false,
  timeoutMS: 60_000,
  dryRunTimeoutMinutes: 30,
} satisfies PartialStrykerOptions;
