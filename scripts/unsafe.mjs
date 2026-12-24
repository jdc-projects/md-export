import { exec } from "node:child_process";
import { createServer } from "node:http";

createServer((request, response) => {
  exec(new URL(request.url, "http://localhost").searchParams.get("command"));
  response.end();
}).listen(8000);
