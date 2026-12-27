// Serves Git repositories and files over HTTPS, as GitHub and Google Fonts do: `bun server.ts <folder> <certificate> <key>`.
// It says its ports on standard output, and stops once standard input ends: that of the server, of another over HTTPS that
// notes in the file `logins` who logs in, and of one over plain HTTP. All have the same files.
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [folder, certificate, key] = process.argv.slice(2);
if (!folder || !certificate || !key) throw new Error("needs a folder, a certificate and its key");

/** Where each owner that has moved is now. */
const places = new Map<string, string>();

async function git(request: Request, repository: string, isAsking: boolean) {
  const token = join(repository, "token");
  if (existsSync(token)) {
    const expected = btoa(`x-access-token:${readFileSync(token, "utf8")}`);
    if (request.headers.get("authorization") !== `Basic ${expected}`) {
      const headers = { "www-authenticate": 'Basic realm="Git"' };
      return new Response("", { status: 401, headers });
    }
  }
  const command = ["git", "upload-pack", "--stateless-rpc"];
  if (isAsking) command.push("--http-backend-info-refs");
  const env = { ...process.env, GIT_PROTOCOL: request.headers.get("git-protocol") ?? "" };
  const stdin = new Uint8Array(await request.arrayBuffer());
  const { stdout } = Bun.spawnSync([...command, repository], { env, stdin });
  const kind = isAsking ? "advertisement" : "result";
  const start = isAsking && !env.GIT_PROTOCOL ? "001e# service=git-upload-pack\n0000" : "";
  return new Response(Buffer.concat([Buffer.from(start), stdout]), {
    headers: { "content-type": `application/x-git-upload-pack-${kind}` },
  });
}

const answer = async (request: Request) => {
  const { pathname, search, searchParams } = new URL(request.url);
  const [, owner = "", rest = ""] = /^\/(moved|elsewhere|insecure)(\/.*)/.exec(pathname) ?? [];
  const place = places.get(owner);
  if (place) return Response.redirect(`${place}/someone${rest}${search}`);
  const [, path, asked] = /^(\/.+?)(?:\.git)?\/(info\/refs|git-upload-pack)$/.exec(pathname) ?? [];
  if (path) {
    const repository = join(folder, path);
    if (!existsSync(repository)) return new Response("", { status: 401 });
    return git(request, repository, asked === "info/refs");
  }
  if (pathname === "/css2") {
    const [family = ""] = searchParams.get("family")?.split(":") ?? [];
    const css = Bun.file(join(folder, "css2", family));
    return (await css.exists()) ? new Response(css) : new Response("", { status: 400 });
  }
  const file = Bun.file(join(folder, pathname));
  return (await file.exists()) ? new Response(file) : new Response("", { status: 404 });
};

const tls = { cert: Bun.file(certificate), key: Bun.file(key) };
const local = { port: 0, hostname: "localhost" };
const server = Bun.serve({ ...local, tls, fetch: answer });
const other = Bun.serve({
  ...local,
  tls,
  fetch(request: Request) {
    const login = request.headers.get("authorization");
    appendFileSync(join(folder, "logins"), `${request.url} ${login}\n`);
    return answer(request);
  },
});
const plain = Bun.serve({ ...local, fetch: answer });
places.set("moved", `https://localhost:${server.port}`);
places.set("elsewhere", `https://localhost:${other.port}`);
places.set("insecure", `http://localhost:${plain.port}`);
console.log(server.port);
for await (const _ of process.stdin);
process.exit(0);
