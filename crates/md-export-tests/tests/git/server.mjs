// Serves Git repositories and files over HTTPS, as GitHub does: `bun server.mjs <folder> <certificate> <key>`.
// It says its ports on standard output, and stops once standard input ends: that of the server, of another over HTTPS that
// notes in the file `logins` who logs in, and of one over plain HTTP. All have the same files.
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [folder, certificate, key] = process.argv.slice(2);

async function git(request, repository, isAsking) {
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

async function answer(request) {
  const { pathname, search } = new URL(request.url);
  // Each of these owners has moved.
  const moved = /^\/(moved|elsewhere|insecure)(\/.*)/.exec(pathname);
  if (moved) return Response.redirect(`${places[moved[1]]}/someone${moved[2]}${search}`);
  const asked = /^(\/.+?)(?:\.git)?\/(info\/refs|git-upload-pack)$/.exec(pathname);
  if (asked) {
    const repository = join(folder, asked[1]);
    if (!existsSync(repository)) return new Response("", { status: 401 });
    return git(request, repository, asked[2] === "info/refs");
  }
  const file = Bun.file(join(folder, pathname));
  return (await file.exists()) ? new Response(file) : new Response("", { status: 404 });
}

const tls = { cert: Bun.file(certificate), key: Bun.file(key) };
const start = (options) => Bun.serve({ port: 0, hostname: "localhost", fetch: answer, ...options });
const server = start({ tls });
const other = start({
  tls,
  fetch(request) {
    const login = request.headers.get("authorization");
    appendFileSync(join(folder, "logins"), `${request.url} ${login}\n`);
    return answer(request);
  },
});
const plain = start({});
const places = {
  moved: `https://localhost:${server.port}`,
  elsewhere: `https://localhost:${other.port}`,
  insecure: `http://localhost:${plain.port}`,
};
console.log(server.port);
for await (const _ of process.stdin);
process.exit(0);
