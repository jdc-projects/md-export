// Checks that every way to install leads to a release, once it is out: bun scripts/check-published.ts <version> <its SHA256SUMS>
// It installs nothing, as the release's own run has installed these files. It compares what users reach with the checksums.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";

const LONGEST = 20 * 60_000; // as the website is published again only after the release
const PAUSE = 20_000;
const REGISTRY = "https://ghcr.io";
const RELEASES = "https://github.com/jdc-projects/md-export/releases";
const WEBSITE = "https://md-export.jdc-projects.dev";

type Get = (url: string, headers?: Record<string, string>) => Promise<Uint8Array>;

const sha256 = (data: Uint8Array) => createHash("sha256").update(data).digest("hex");

/** What does not lead to the release yet, and why. */
export async function wrong(version: string, sums: string, get: Get): Promise<string[]> {
  const files = sums
    .trim()
    .split("\n")
    .map((line) => {
      const [sum = "", name = ""] = line.split("  ");
      return { name, sum };
    });
  const text = async (url: string) => new TextDecoder().decode(await get(url));
  const expect = (found: string, wanted: string, where: string) => {
    if (!found.includes(wanted)) throw new Error(`${where} does not have ${wanted}`);
  };
  const filesOf = (kind: RegExp) => {
    const found = files.filter(({ name }) => kind.test(name));
    if (found.length === 0) throw new Error(`the release has no ${kind.source}`);
    return found;
  };
  /** Checks that a list has the address and checksum of each archive or package of this kind. */
  const expectFiles = (found: string, kind: RegExp, where: string) => {
    for (const { name, sum } of filesOf(kind)) {
      expect(found, `download/v${version}/${name}`, where);
      expect(found, sum, where);
    }
  };
  const field = (found: string, name: RegExp, where: string) => {
    const value = name.exec(found)?.[1];
    if (!value) throw new Error(`${where} does not have ${name.source}`);
    return value;
  };

  const checks: Record<string, () => Promise<void>> = {
    "install scripts": async () => {
      for (const script of ["install.sh", "install.ps1"]) {
        const url = `${RELEASES}/latest/download/${script}`;
        expect(sums, `${sha256(await get(url))}  ${script}`, "SHA256SUMS");
      }
    },
    "md-export upgrade": async () => {
      const url = `${RELEASES}/latest/download/SHA256SUMS`;
      if ((await text(url)) !== sums) throw new Error(`${url} is of another release`);
    },
    apt: async () => {
      const sources = await text(`${WEBSITE}/linux/md-export.sources`);
      const uri = field(sources, /^URIs: (.+)$/m, "md-export.sources");
      const index = `${uri}${field(sources, /^Suites: (.+)$/m, "md-export.sources")}`;
      const packages = await get(`${index}Packages`);
      expect(await text(`${index}InRelease`), sha256(packages), "InRelease");
      expectFiles(new TextDecoder().decode(packages), /\.deb$/, "Packages");
    },
    dnf: async () => {
      const repo = await text(`${WEBSITE}/linux/md-export.repo`);
      const url = field(repo, /^baseurl=(.+)$/m, "md-export.repo");
      await get(field(repo, /^gpgkey=(.+)$/m, "md-export.repo"));
      // All that the release has for it, with the signature, which may arrive later than the rest.
      const archive = `md-export-${version}-rpm-index.tar.gz`;
      const kept = await new Bun.Archive(
        await get(`${RELEASES}/download/v${version}/${archive}`),
      ).files();
      for (const [name, file] of kept) {
        const served = await get(`${url}${name.replace(/^rpm\//, "")}`);
        if (sha256(served) !== sha256(await file.bytes())) throw new Error(`${name} is another`);
      }
      const index = await text(`${url}repodata/repomd.xml`);
      const list = field(index, /<location href="([^"]+-primary\.xml\.gz)"/, "repomd.xml");
      const packages = gunzipSync(await get(`${url}${list}`)).toString();
      // The address is in two parts there: that of the release, and the name.
      expect(packages, `/download/v${version}/"`, list);
      for (const { name, sum } of filesOf(/\.rpm$/)) {
        expect(packages, `href="${name}"`, list);
        expect(packages, sum, list);
      }
    },
    Homebrew: async () => {
      const file = "homebrew-tap/HEAD/Formula/md-export.rb";
      const formula = await text(`https://raw.githubusercontent.com/jdc-projects/${file}`);
      expectFiles(formula, /(apple-darwin|linux-gnu)\.tar\.gz$/, "the formula");
    },
    Scoop: async () => {
      const file = "scoop-bucket/HEAD/bucket/md-export.json";
      const manifest = await text(`https://raw.githubusercontent.com/jdc-projects/${file}`);
      expect(manifest, `"version": "${version}"`, "the manifest");
      expectFiles(manifest, /\.zip$/, "the manifest");
    },
    "container image": async () => {
      const name = "jdc-projects/md-export-cli";
      // Whoever pulls it without an account does this too, and gets nothing if it is private.
      const answer = await text(`${REGISTRY}/token?service=ghcr.io&scope=repository:${name}:pull`);
      const token = field(answer, /"token":"([^"]+)"/, "the registry's answer");
      const list = async (tag: string) => {
        const headers = {
          Accept: "application/vnd.oci.image.index.v1+json",
          Authorization: `Bearer ${token}`,
        };
        const found = await get(`${REGISTRY}/v2/${name}/manifests/${tag}`, headers);
        return new TextDecoder().decode(found);
      };
      const own = await list(version);
      for (const processor of ["amd64", "arm64"]) expect(own, `"${processor}"`, `:${version}`);
      for (const tag of [version.replace(/\.\d+$/, ""), version.replace(/\..*/, ""), "latest"])
        if ((await list(tag)) !== own) throw new Error(`:${tag} is another`);
    },
    website: async () => {
      expect(await text(`${WEBSITE}/install/`), `download/v${version}/`, "its install page");
    },
  };
  const results = await Promise.all(
    Object.entries(checks).map(async ([name, check]) => {
      try {
        await check();
        return [];
      } catch (error) {
        return [`${name}: ${error instanceof Error ? error.message : String(error)}`];
      }
    }),
  );
  return results.flat();
}

/** Looks again and again until nothing is wrong, and gives what still is when the time is over. */
export async function settle(look: () => Promise<string[]>, longest: number, pause: number) {
  const end = Date.now() + longest;
  let left = await look();
  while (left.length > 0 && Date.now() < end) {
    console.log(`Not yet:\n${left.join("\n")}\n`);
    await Bun.sleep(pause);
    left = await look();
  }
  return left;
}

async function download(url: string, headers: Record<string, string> = {}) {
  const response = await fetch(url, { headers, signal: AbortSignal.timeout(30_000) });
  if (!response.ok) throw new Error(`${url} gives ${response.status}`);
  return response.bytes();
}

if (import.meta.main) {
  const [version, file] = process.argv.slice(2);
  if (!version || !file) throw new Error("needs a version and the release's SHA256SUMS");
  const sums = readFileSync(file, "utf8");
  const left = await settle(() => wrong(version, sums, download), LONGEST, PAUSE);
  for (const problem of left) console.log(`::error::${problem}`);
  if (left.length > 0) process.exit(1);
  console.log(`Every way to install leads to ${version}`);
}
