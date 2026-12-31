// Tests the install scripts, and `md-export upgrade`, with small made-up releases:
// - with the real one too, if MD_EXPORT_RELEASE_FILES is a folder of everything in it;
// - in a container, if MD_EXPORT_IMAGE names an image that has curl.
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  setDefaultTimeout,
  test,
} from "bun:test";
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, sep } from "node:path";
import { pathToFileURL } from "node:url";

setDefaultTimeout(300_000);

const windows = process.platform === "win32";
const mac = process.platform === "darwin";
const image = process.env.MD_EXPORT_IMAGE;
const engine = Bun.which("docker") ?? "podman";
const alpine = image?.includes("alpine") ?? false;
const real = process.env.MD_EXPORT_RELEASE_FILES;
if (windows && !process.env.CI) {
  console.warn(
    "Skipped, as these change your own PATH and put it back at the end. To run them, set CI to 1.",
  );
  process.exit(0);
}

const repository = join(import.meta.dirname, "..");
const script = windows ? "install.ps1" : "install.sh";
const source = readFileSync(join(import.meta.dirname, script), "utf8");
const program = windows ? "md-export.exe" : "md-export";
const system32 = `${process.env.SystemRoot}\\System32`;
const old = "0.0.1";
const newer = "99.0.0-rc.1";
const damaged = "98.0.0";
const version = real ? /md-export-(.+)-schemas/.exec(readdirSync(real).join("\n"))?.[1] : "0.1.0";
if (!version) throw new Error("the release has no schemas");
const targets = windows
  ? ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"]
  : ["x86_64", "aarch64"].flatMap((cpu) => [`${cpu}-apple-darwin`, `${cpu}-unknown-linux-gnu`]);

const isHere = (target: string) =>
  target.startsWith(process.arch === "arm64" ? "aarch64" : "x86_64") &&
  (windows || target.includes(mac && !image ? "apple" : "linux"));

const temporary = realpathSync.native(mkdtempSync(join(tmpdir(), "md-export install ")));
const releases = join(temporary, "releases");
const releaseFolder = (name: string) => join(releases, "download", `v${name}`);
// What `mise run dist` made, to be updated; with the real release, that is.
const built = join(repository, "target/dist", program);
let home: string, root: string, bin: string, installed: string;
type Environment = Record<string, string | undefined>;
let environment: Environment;
type Options = { input?: string; env?: Environment; extraPath?: string[] };

async function run(command: string[], { input = "", env = {}, extraPath = [] }: Options = {}) {
  const variables: Environment = { ...environment, ...env };
  variables.PATH = [...extraPath, variables.PATH].join(delimiter);
  let everything = command;
  if (image) {
    const mounts = [temporary, ...(real ? [realpathSync(real)] : [])];
    everything = [
      engine,
      "run",
      "--rm",
      "--interactive",
      "--user",
      `${process.getuid?.()}:${process.getgid?.()}`,
    ];
    everything.push(...mounts.flatMap((path) => ["--volume", `${path}:${path}`]));
    everything.push(
      ...Object.entries(variables).flatMap(([name, value]) => ["--env", `${name}=${value}`]),
    );
    everything.push(image, ...command);
  }
  const child = Bun.spawn(everything, {
    env: image ? process.env : variables,
    stdin: new Blob([input]),
    stdout: "pipe",
    stderr: "pipe",
  });
  const [out, err, code] = await Promise.all([
    child.stdout.text(),
    child.stderr.text(),
    child.exited,
  ]);
  return { code, out, err: err.replace(/\s+/g, " ") };
}

async function made(command: string[], options?: Options) {
  const result = await run(command, options);
  expect(result).toMatchObject({ code: 0 });
  return result;
}

// Each has a program that only gives its version, or with `wait` waits.
type Release = {
  says?: string;
  damaged?: boolean;
  noisy?: boolean;
  only?: string[];
  copyOf?: string;
};
async function makeRelease(
  name: string,
  { says = name, damaged = false, noisy = false, only = targets, copyOf }: Release = {},
) {
  const to = releaseFolder(name);
  mkdirSync(to, { recursive: true });
  writeFileSync(join(to, script), source.replace("@VERSION@", name));
  let sums = "";
  for (const target of only) {
    const folder = `md-export-${name}-${target}`;
    const archive = `${folder}${windows ? ".zip" : ".tar.gz"}`;
    mkdirSync(join(to, folder));
    writeFileSync(join(to, folder, "target"), target);
    writeFileSync(join(to, folder, "version"), says);
    if (noisy) writeFileSync(join(to, folder, "noisy"), "");
    if (copyOf || windows) cpSync(copyOf ?? join(temporary, program), join(to, folder, program));
    else
      writeFileSync(
        join(to, folder, program),
        `#!/bin/sh\n${noisy ? "echo harmless >&2\n" : ""}echo "md-export ${says}"\n`,
        {
          mode: 0o755,
        },
      );
    const tar = windows ? [`${system32}\\tar.exe`, "-a", "-cf"] : ["tar", "--no-xattrs", "-czf"];
    const packed = Bun.spawnSync([...tar, archive, folder], {
      cwd: to,
      env: { ...process.env, COPYFILE_DISABLE: "1" },
    });
    expect(packed.exitCode).toBe(0);
    rmSync(join(to, folder), { recursive: true });
    const sum = new Bun.CryptoHasher("sha256")
      .update(readFileSync(join(to, archive)))
      .digest("hex");
    sums += `${damaged ? sum.replace(/./g, "0") : sum}  ${archive}\n`;
  }
  const sum = new Bun.CryptoHasher("sha256").update(readFileSync(join(to, script))).digest("hex");
  sums += `${sum}  ${script}\n${sum}  md-export-${name}-schemas.tar.gz\n`;
  writeFileSync(join(to, "SHA256SUMS"), sums);
}

function makeLatest(name: string) {
  const to = join(releases, "latest/download");
  mkdirSync(to, { recursive: true });
  cpSync(join(releaseFolder(name), "SHA256SUMS"), join(to, "SHA256SUMS"));
}

type UserPath = { kind?: string; value?: string };
const registry = (action: string, ...rest: string[]) =>
  Bun.spawnSync([`${system32}\\reg.exe`, action, "HKCU\\Environment", "/v", "Path", ...rest]);
function userPath(): UserPath {
  const [, kind, value] =
    /Path\s+(REG_\w+)\s+(.*?)\r?\n/.exec(registry("query").stdout.toString()) ?? [];
  return { kind, value };
}
const setUserPath = ({ kind, value = "" }: UserPath) =>
  kind ? registry("add", "/t", kind, "/d", value, "/f") : registry("delete", "/f");
const pathBefore: UserPath = windows ? userPath() : {};

// The command that the website gives.
function removal() {
  const page = readFileSync(join(repository, "website/docs/install.md"), "utf8");
  const [line] = (windows ? /^cmd .*rmdir.*$/m : /^rm -r .*$/m).exec(page) ?? [];
  if (!line) throw new Error("the website has no command to remove it");
  return line;
}

// What an install may change, without the folders above it.
function state() {
  const found: Record<string, string | number> = {};
  for (const place of windows ? [root] : [join(home, ".local")]) {
    if (!existsSync(place)) continue;
    for (const entry of readdirSync(place, { recursive: true, withFileTypes: true })) {
      const path = join(entry.parentPath, entry.name);
      if (entry.isSymbolicLink()) found[path] = readlinkSync(path);
      else if (entry.isFile()) found[path] = readFileSync(path).length;
      else if (path.startsWith(root + sep)) found[path] = "a folder";
    }
  }
  return { found, path: windows ? userPath() : {} };
}

beforeAll(async () => {
  // Now, or what it says of that would be among what the first test runs says.
  if (image) expect(Bun.spawnSync([engine, "pull", "--quiet", image]).success).toBe(true);
  if (windows) {
    const code = `using System; using System.IO; class Program { static void Main(string[] all) {
      if (File.Exists(AppDomain.CurrentDomain.BaseDirectory + "noisy")) Console.Error.WriteLine("harmless");
      Console.WriteLine("md-export " + File.ReadAllText(AppDomain.CurrentDomain.BaseDirectory + "version"));
      if (all[0] == "wait") Console.ReadLine(); } }`;
    const compile = `Add-Type -OutputType ConsoleApplication -OutputAssembly '${join(temporary, program)}' -TypeDefinition '${code}'`;
    const { PSModulePath: _, ...env } = process.env; // PowerShell 7's own confuses Windows PowerShell
    const compiled = Bun.spawnSync(["powershell.exe", "-NoProfile", "-Command", compile], { env });
    expect(compiled.stderr.toString()).toBe("");
  }
  for (const name of real ? [old, newer] : [old, version, newer]) await makeRelease(name);
  if (real) symlinkSync(realpathSync(real), releaseFolder(version), "junction");
  await makeRelease(damaged, { damaged: true });
  await makeRelease("3.0.0", { says: "3.0.1" });
  await makeRelease("6.0.0", { noisy: true });
  await makeRelease("4.0.0", { only: [] });
  writeFileSync(join(temporary, script), source);
});

/** Deletes a folder. Windows may keep a program that has just ended open for some seconds. */
function tidy(folder: string) {
  const end = Date.now() + (windows ? 15_000 : 0);
  for (;;) {
    try {
      rmSync(folder, { recursive: true, force: true });
      return;
    } catch (error) {
      if (Date.now() > end) throw error; // something still runs, which is a fault
    }
    Bun.sleepSync(200);
  }
}

beforeEach(() => {
  home = mkdtempSync(join(temporary, "a home "));
  root = windows ? join(home, "Programs", "md-export") : join(home, ".local/share/md-export");
  bin = windows ? join(root, "current") : join(home, ".local/bin");
  installed = join(bin, program);
  environment = { MD_EXPORT_RELEASES: pathToFileURL(releases).href };
  if (windows) {
    environment = { ...process.env, ...environment, LOCALAPPDATA: home, PATH: process.env.PATH };
    delete environment.Path;
    setUserPath({ kind: "REG_EXPAND_SZ", value: "%SystemRoot%\\first;C:\\the second" });
  } else {
    Object.assign(environment, {
      HOME: home,
      SHELL: "/bin/zsh",
      PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
    });
  }
});

afterEach(() => {
  if (!windows) Bun.spawnSync(["chmod", "-R", "u+w", home]);
  tidy(home);
});

afterAll(() => {
  if (windows) setUserPath(pathBefore);
  tidy(temporary);
});

describe.each(windows ? ["powershell.exe", "pwsh.exe"] : ["sh"])("with %s", (shell) => {
  const command = (file: string) =>
    windows ? [shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", file] : [shell, file];
  const inShell = (line: string) =>
    windows
      ? [shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", line]
      : [shell, "-c", line];
  const install = (name: string, options?: Options) =>
    run(command(join(releaseFolder(name), script)), options);

  async function madeInstall(name: string, options?: Options) {
    return made(command(join(releaseFolder(name), script)), options);
  }

  // In the container if there is one, as Podman on macOS may be slow to notice what is gone.
  const remove = (path: string) =>
    windows ? rmSync(path, { recursive: true }) : made(["rm", "-r", path]);

  async function works(name: string) {
    expect((await made([installed, "--version"])).out.trim()).toBe(`md-export ${name}`);
    const inside = readdirSync(root).sort();
    expect(inside).toEqual([name, ...(windows ? ["current"] : []), "installed-by-script"].sort());
    expect(readFileSync(join(root, "installed-by-script"), "utf8")).toBe("1\n");
    if (!windows) expect(readdirSync(bin)).toEqual([program]);
  }

  async function changesNothing(message: string, action: () => ReturnType<typeof run>) {
    const before = state();
    const { code, err } = await action();
    expect(err).toContain(message);
    expect(code).not.toBe(0);
    expect(state()).toEqual(before);
  }

  test.skipIf(!alpine)("stops on a system without glibc", async () => {
    await changesNothing("needs glibc, which this system does not have", () => install(version));
  });

  describe.skipIf(alpine)("on a supported system", () => {
    test("installs, updates and is removed as the website says", async () => {
      for (const name of [old, version]) {
        expect(await install(name)).toMatchObject({ code: 0, err: "" });
        await works(name);
      }
      if (real) {
        const page = join(home, "page.md");
        cpSync(join(repository, "plugins/mermaid/sample.md"), page);
        expect(await run([installed, "convert", page])).toMatchObject({ code: 0, err: "" });
        expect(readFileSync(join(home, "page.pdf")).subarray(0, 5).toString()).toBe("%PDF-");
      }
      expect((await madeInstall(version)).out).toContain("already installed");
      await works(version);
      expect(await install(newer)).toMatchObject({ code: 0, err: "" });
      await works(newer);

      await made(inShell(removal()));
      expect(state().found).toEqual({});
      expect(existsSync(root)).toBe(false);
    });

    test("installs when piped, and leaves the terminal open", async () => {
      const file = join(releaseFolder(version), script);
      const piped = windows
        ? run(
            inShell(
              `Get-Content -Raw '${file}' | Invoke-Expression; md-export --version; 'still open'`,
            ),
          )
        : run([shell], { input: readFileSync(file, "utf8") });
      const { code, out } = await piped;
      expect(code).toBe(0);
      if (windows) expect(out).toMatch(/md-export [\d.]+\S*\s+still open/);
      await works(version);
      if (!windows) return;
      const failing = `try { Get-Content -Raw '${join(temporary, script)}' | Invoke-Expression } catch { "caught $_" }; 'still open'`;
      expect((await made(inShell(failing))).out).toMatch(/caught This copy[^]*still open/);
    });

    test("does nothing when cut off", async () => {
      const text = readFileSync(join(releaseFolder(version), script), "utf8").trimEnd();
      const cuts = [0.1, 0.25, 0.5, 0.75, 0.9].map((part) => Math.round(text.length * part));
      cuts.push(text.length - 1);
      const before = state();
      for (const cut of cuts) {
        const part = join(home, "part");
        writeFileSync(part, text.slice(0, cut));
        if (windows) await run(inShell(`Get-Content -Raw '${part}' | Invoke-Expression`));
        else await run([shell], { input: text.slice(0, cut) });
        expect(state()).toEqual(before);
      }
    });

    test.each([
      [damaged, "is wrong, so nothing was installed"],
      ["3.0.0", "does not run here, so nothing was installed"],
      ["4.0.0", "4.0.0 has no md-export-4.0.0-"],
      ["5.0.0", "annot download"],
    ])("a release that is no good (%s) changes nothing", async (bad, message) => {
      const attempt = () =>
        run(command(join(temporary, script)), { env: { MD_EXPORT_VERSION: bad } });
      await changesNothing(message, attempt);
      expect(existsSync(root)).toBe(false);
      await madeInstall(old);
      await changesNothing(message, attempt);
      await works(old);
    });

    test.each([
      ["", "belongs to no release"],
      ["../1.0.0", "is not a version"],
    ])("needs a version, not '%s'", async (given, message) => {
      await changesNothing(message, () =>
        run(command(join(temporary, script)), { env: { MD_EXPORT_VERSION: given } }),
      );
    });

    test("refuses to download over plain HTTP", async () => {
      const env = { MD_EXPORT_RELEASES: "http://localhost" };
      await changesNothing("must start with https://", () => install(version, { env }));
    });

    test("stops if another is on PATH", async () => {
      const other = join(home, "other place");
      mkdirSync(other);
      writeFileSync(join(other, program), "", { mode: 0o755 });
      await changesNothing(join(other, program), () => install(version, { extraPath: [other] }));
      if (!windows) return;
      setUserPath({ kind: "REG_SZ", value: other });
      await changesNothing(join(other, program), () => install(version));
    });

    test.skipIf(windows)("stops if another is where the link goes", async () => {
      mkdirSync(bin, { recursive: true });
      writeFileSync(installed, "", { mode: 0o755 });
      await changesNothing(installed, () => install(version));
      rmSync(installed);
      symlinkSync("/nowhere/md-export", installed);
      await changesNothing(installed, () => install(version));
    });

    test("stops if it cannot write", async () => {
      if (windows) {
        writeFileSync(dirname(root), "");
        await changesNothing("Cannot write to", () => install(version));
        return;
      }
      for (const closed of [dirname(root), bin]) {
        mkdirSync(closed, { recursive: true });
        chmodSync(closed, 0o555);
        await changesNothing("cannot write to", () => install(version));
        chmodSync(closed, 0o755);
      }
    });

    test("lets only one run at a time", async () => {
      await madeInstall(old);
      for (let round = 0; round < (windows ? 2 : 5); round++) {
        const names = round % 2 ? [version, newer] : [newer, version];
        const results = await Promise.all(names.map((name) => install(name)));
        expect(results.some(({ code }) => code === 0)).toBe(true);
        for (const { code, err } of results)
          if (code) expect(err).toContain("another install is running");
        const now = (await made([installed, "--version"])).out.trim().replace("md-export ", "");
        expect(names).toContain(now);
        await works(now);
      }
      if (windows) return;
      writeFileSync(join(root, ".lock"), "");
      await changesNothing(`delete ${join(root, ".lock")}`, () => install(old));
    });

    // One PowerShell is enough, as md-export uses none.
    test.skipIf(shell === "pwsh.exe")("is upgraded by md-export itself", async () => {
      let from = version;
      if (!real) {
        if (image || !existsSync(built))
          throw new Error("needs `mise run dist` first, and no image");
        from = (await made([built, "--version"])).out.trim().replace("md-export ", "");
        await makeRelease(from, { copyOf: built, only: targets.filter(isHere) });
      }
      const settings = join(home, windows ? "settings" : ".config", "md-export");
      const own = {
        "md-export.yaml": "version: 1\n",
        "trust.json": '{"version":1,"directories":[]}',
      };
      mkdirSync(settings, { recursive: true });
      for (const [name, text] of Object.entries(own)) writeFileSync(join(settings, name), text);
      const upgrade = () =>
        run([installed, "upgrade"], { env: windows ? { APPDATA: dirname(settings) } : {} });

      await madeInstall(from);
      makeLatest(damaged);
      await changesNothing("is wrong, so nothing was installed", upgrade);
      await works(from);

      // It says that it has the version of the old one, so only its folder tells.
      const next = "97.0.0";
      await makeRelease(next, {
        copyOf: join(root, from, program),
        only: targets.filter(isHere),
      });
      const files = () =>
        readdirSync(join(root, from), { recursive: true, encoding: "utf8" }).sort();
      const before = files();
      makeLatest(next);
      const { code, out, err } = await upgrade();
      expect({ code, err }).toEqual({ code: 0, err: "" });
      expect(out).toBe(
        `Upgrading md-export from ${from} to ${next}\nUpgraded md-export to ${next}\n`,
      );
      expect(realpathSync(installed)).toBe(realpathSync(join(root, next, program)));
      // Windows was running it, so the next run deletes it.
      if (windows) expect(files()).toEqual(before);
      else expect(existsSync(join(root, from))).toBe(false);
      await madeInstall(newer);
      // Windows may hold the old version for a moment after it ends. The next run deletes it then.
      if (windows && existsSync(join(root, from))) await madeInstall(newer);
      await works(newer);
      for (const [name, text] of Object.entries(own))
        expect(readFileSync(join(settings, name), "utf8")).toBe(text);
    });

    // The last ones whose command for this was `update`, from GitHub.
    test.skipIf(!real || alpine || shell === "pwsh.exe").each(["1.2.0", "1.3.0"])(
      "a real %s gets here with update",
      async (from) => {
        const github = { MD_EXPORT_RELEASES: "", MD_EXPORT_VERSION: from };
        await made(command(join(temporary, script)), { env: github });
        await works(from);
        makeLatest(version);
        const { out } = await made([installed, "update"]);
        expect(out).toEndWith(`Updated md-export to ${version}\n`);
        // Windows may hold the old version for a moment after it ends. The next run deletes it then.
        if (windows && existsSync(join(root, from))) await madeInstall(version);
        await works(version);
      },
    );

    test("does not mind what a good program writes to stderr", async () => {
      const file = join(releaseFolder("6.0.0"), script);
      await made(windows ? inShell(`& '${file}' 2>&1 | Out-String`) : command(file));
      await works("6.0.0");
    });

    test("deletes nothing that it did not make", async () => {
      const notes = join(root, "2024-notes");
      mkdirSync(notes, { recursive: true });
      await changesNothing("holds something else", () => install(version));
      await remove(root);
      await madeInstall(old);
      const kept = ["2024-notes", "2024.01.02 notes"].map((name) => join(root, name));
      for (const folder of kept) mkdirSync(folder);
      await madeInstall(version);
      for (const folder of kept) {
        expect(existsSync(folder)).toBe(true);
        rmSync(folder, { recursive: true });
      }
      await works(version);
    });

    test("recovers from a first run that was cut short", async () => {
      mkdirSync(join(root, windows ? ".new-cut short" : ".new"), { recursive: true });
      writeFileSync(join(root, "installed-by-script"), "1\n");
      if (!windows) {
        writeFileSync(join(root, ".lock"), "");
        await changesNothing("one was cut short", () => install(version));
        await remove(join(root, ".lock"));
      }
      await madeInstall(version);
      await works(version);
    });

    test("repairs what is broken", async () => {
      await madeInstall(version);
      await remove(join(root, version, program));
      expect((await madeInstall(version)).out).toContain("Installed");
      await works(version);
      await remove(windows ? bin : installed);
      await madeInstall(version);
      await works(version);
    });

    describe.skipIf(!windows)("on Windows", () => {
      test("adds to PATH once, and keeps what is there", async () => {
        const { value } = userPath();
        for (const name of [old, version]) {
          await madeInstall(name);
          expect(userPath()).toEqual({ kind: "REG_EXPAND_SZ", value: `${value};${bin}` });
        }
        setUserPath({ kind: "REG_SZ", value: "C:\\only" });
        await madeInstall(version);
        expect(userPath()).toEqual({ kind: "REG_SZ", value: `C:\\only;${bin}` });
        setUserPath({});
        await madeInstall(version);
        expect(userPath()).toEqual({ kind: "REG_EXPAND_SZ", value: bin });
      });

      test("knows its own folder by a short name, or in other letters", async () => {
        const short = Bun.spawnSync(
          ["cmd.exe", "/d", "/c", 'for %I in ("%LOCALAPPDATA%") do @echo %~sI'],
          {
            env: environment,
            windowsVerbatimArguments: true,
          },
        );
        expect(short.success).toBe(true);
        const names = [short.stdout.toString().trim(), home.toUpperCase()];
        const { value } = userPath();
        await madeInstall(old);
        for (const LOCALAPPDATA of names) {
          expect(existsSync(LOCALAPPDATA)).toBe(true);
          const extraPath = [join(LOCALAPPDATA, "Programs", "md-export", "current")];
          await madeInstall(version, { env: { LOCALAPPDATA }, extraPath });
          expect(userPath().value).toBe(`${value};${bin}`);
          await works(version);
        }
      });

      test("is removed from a path that cmd could take for two commands", async () => {
        const LOCALAPPDATA = mkdtempSync(join(realpathSync.native(tmpdir()), "A&B-"));
        try {
          mkdirSync(join(LOCALAPPDATA, "Programs", "md-export"), { recursive: true });
          await made(inShell(removal()), { env: { LOCALAPPDATA } });
          expect(readdirSync(join(LOCALAPPDATA, "Programs"))).toEqual([]);
        } finally {
          rmSync(LOCALAPPDATA, { recursive: true, force: true });
        }
      });

      test("updates while the old one runs", async () => {
        await madeInstall(old);
        const running = Bun.spawn([installed, "wait"], { stdin: "pipe", stdout: "pipe" });
        await running.stdout.getReader().read();
        await madeInstall(newer);
        expect((await made([installed, "--version"])).out.trim()).toBe(`md-export ${newer}`);
        expect(readdirSync(join(root, old)).sort()).toEqual([program, "target", "version"]);
        running.kill();
        await running.exited;
        await madeInstall(newer);
        await works(newer);
      });
    });

    describe.skipIf(windows)("on macOS and Linux", () => {
      const tools = (scripts: Record<string, string>) => {
        const folder = mkdtempSync(join(home, "tools "));
        for (const [name, text] of Object.entries(scripts))
          writeFileSync(join(folder, name), `#!/bin/sh\n${text}\n`, { mode: 0o755 });
        return { extraPath: [folder] };
      };

      test("says which line puts it on PATH", async () => {
        const line = 'export PATH="$HOME/.local/bin:$PATH"';
        const { out } = await madeInstall(version);
        expect(out).toContain(join(home, ".zshrc"));
        expect(out).toContain(line);
        const again = await madeInstall(version, {
          extraPath: [bin],
        });
        expect(again.out).not.toContain(line);
      });

      test("cleans up when it is stopped", async () => {
        const stopped = tools({ curl: "kill -TERM $PPID; sleep 1" });
        const before = state();
        expect((await install(version, stopped)).code).not.toBe(0);
        expect(state()).toEqual(before);
        const file = join(releaseFolder(version), script);
        await run(inShell(`sh '${file}' | true`));
        await works(version);
        // Whatever comes while it takes the lock must not leave that behind.
        const mkdir = tools({
          mkdir: '/bin/mkdir "$@" && case $1 in */.new) kill -TERM $PPID ;; esac',
        });
        await install(old, mkdir);
        for (const name of [".new", ".lock"]) expect(existsSync(join(root, name))).toBe(false);
      });

      test("refuses the HOME of another user", async () => {
        await changesNothing("another user's", () => install(version, tools({ id: "echo 12345" })));
      });

      test.each(["relative", "/absolute"])(
        "respects XDG_DATA_HOME only if absolute: %s",
        async (kind) => {
          const absolute = kind === "/absolute";
          if (absolute) root = join(home, "my data/md-export");
          const XDG_DATA_HOME = absolute ? dirname(root) : "relative";
          await madeInstall(version, { env: { XDG_DATA_HOME } });
          await works(version);
        },
      );

      test("stops on systems it does not support", async () => {
        const stops = (message: string, scripts: Record<string, string>) =>
          changesNothing(message, () => install(version, tools(scripts)));
        const linux = 'if [ "$1" = -m ]; then echo x86_64; else echo Linux; fi';
        await stops("needs glibc", { uname: linux, getconf: "exit 1" });
        await stops("glibc 2.28", { uname: linux, getconf: "echo glibc 2.27" });
        await stops("macOS 13", { uname: "echo Darwin", sw_vers: "echo 12.7.6" });
        await stops("processor, riscv64", {
          uname: 'if [ "$1" = -m ]; then echo riscv64; else echo Linux; fi',
          getconf: "echo glibc 2.40",
        });
        await stops("install.ps1", { uname: "echo MINGW64_NT-10.0" });
      });

      test("installs only 1.0.0 on a Mac with an Intel processor", async () => {
        const intel = tools({
          uname: 'if [ "$1" = -m ]; then echo x86_64; else echo Darwin; fi',
          sw_vers: "echo 26.2",
          sysctl: "exit 1",
        });
        await changesNothing("1.0.0 was the last version", () => install(version, intel));
        await makeRelease("1.0.0", { only: ["x86_64-apple-darwin"] });
        expect((await install("1.0.0", intel)).code).toBe(0);
        expect(readFileSync(join(root, "1.0.0/target"), "utf8")).toBe("x86_64-apple-darwin");
      });

      const rosetta =
        mac &&
        !image &&
        process.arch === "arm64" &&
        Bun.spawnSync(["arch", "-x86_64", "/usr/bin/true"]).success;
      test.skipIf(!rosetta)("finds an Apple processor under Rosetta", async () => {
        const env = { PATH: "/usr/bin:/bin" }; // without /usr/sbin, which has sysctl
        await made(["arch", "-x86_64", "/bin/sh", join(releaseFolder(old), script)], { env });
        expect(readFileSync(join(root, old, "target"), "utf8")).toBe("aarch64-apple-darwin");
      });

      describe.each(["curl", "wget"])("from a server, with only %s", (downloader) => {
        const servers: Array<Bun.Server<undefined>> = [];
        let env: Environment;

        beforeEach(async () => {
          const folder = mkdtempSync(join(home, "tools "));
          const names =
            "getconf gzip id ln ls mkdir mv readlink rm rmdir sh sha256sum shasum sw_vers sysctl tar uname";
          for (const name of [...names.split(" "), downloader]) {
            const path = Bun.which(name);
            if (path) symlinkSync(path, join(folder, name));
          }
          const key = join(folder, "key.pem");
          const cert = join(folder, "cert.pem");
          const settings = join(folder, "wgetrc");
          const request =
            "req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost -addext subjectAltName=DNS:localhost";
          expect(
            Bun.spawnSync(["openssl", ...request.split(" "), "-keyout", key, "-out", cert]).success,
          ).toBe(true);
          writeFileSync(settings, `ca_certificate = ${cert}\n`);

          const file = ({ pathname }: URL) => new Response(Bun.file(join(releases, pathname)));
          const plain = Bun.serve({ port: 0, fetch: (request) => file(new URL(request.url)) });
          const secure = Bun.serve({
            port: 0,
            tls: { key: Bun.file(key), cert: Bun.file(cert) },
            fetch(request: Request) {
              const url = new URL(request.url);
              if (!url.pathname.startsWith("/plain/")) return file(url);
              return Response.redirect(
                `http://localhost:${plain.port}${url.pathname.slice("/plain".length)}`,
              );
            },
          });
          servers.push(plain, secure);
          const MD_EXPORT_RELEASES = `https://localhost:${secure.port}`;
          env = { PATH: folder, WGETRC: settings, CURL_CA_BUNDLE: cert, MD_EXPORT_RELEASES };
        });

        afterEach(() => Promise.all(servers.splice(0).map((server) => server.stop(true))));

        test.skipIf(Boolean(image) || !Bun.which(downloader))(
          "installs, but not from plain HTTP",
          async () => {
            const plain = { ...env, MD_EXPORT_RELEASES: `${env.MD_EXPORT_RELEASES}/plain` };
            await changesNothing("cannot download", () => install(version, { env: plain }));
            expect(await install(version, { env })).toMatchObject({ code: 0, err: "" });
            await works(version);
          },
        );
      });
    });
  });
});
