// Runs in a copy of the plugins that holds every change, each of them off: lays out an md-export with those plugins in `built`.
import { cpSync, existsSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { bundle } from "../bundle.ts";

const root = join(import.meta.dirname, "../..");
cpSync(join(root, "target/dist"), "built", { recursive: true });
for (const name of readdirSync("plugins"))
  if (existsSync(join("plugins", name, "plugin.ts")))
    await bundle(resolve("plugins", name), resolve("built/plugins", name));
const cover = JSON.stringify(join(import.meta.dirname, "cover.ts"));
writeFileSync("built/runtimes/bunfig.toml", `preload = [${cover}]`);
