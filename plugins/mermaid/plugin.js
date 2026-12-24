// Reads a transform request from stdin, and writes the answer to stdout.
const LONGEST_MESSAGE = 300; // longer ones may quote much of the diagram
const here = import.meta.dir;
const { width, label } = require("./text.node");
const request = await Bun.stdin.json();
const load = async (name) => (0, eval)(await Bun.file(`${here}/${name}`).text());

globalThis.self = globalThis;
await load("utc.js");
await load("mermaid.min.js");
const host = await load("host.js");
const [checked, draw] = await host(request.options, request.date, width);

const shorten = (message) => {
  const line = [...message.split(/\s+/).filter(Boolean).join(" ")];
  return line.length <= LONGEST_MESSAGE
    ? line.join("")
    : line.slice(0, LONGEST_MESSAGE).join("") + "…";
};
const { errors, warnings, possible } = JSON.parse(checked);
const response = { contract: 1, replacements: [], assets: {}, errors, warnings };
if (!request.nodes.length) response.warnings.push(...possible);
if (!errors.length)
  for (const { id, node } of request.nodes) {
    const first = node.position?.start.line ?? 1;
    const problem = ({ message, line }) => ({
      id,
      message: shorten(message),
      line: line ? first + line : undefined,
    });
    const drawing = JSON.parse(await draw(node.value));
    if (drawing.error) {
      response.errors.push(problem(drawing.error));
      continue;
    }
    const { svg, alt } = label(drawing.svg);
    response.assets[id] = { type: "image/svg+xml", data: Buffer.from(svg).toString("base64") };
    response.warnings.push(...drawing.warnings.map(problem));
    const image = { type: "image", url: `asset:${id}`, alt };
    response.replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });
  }
for (const problem of [...response.errors, ...response.warnings])
  problem.message = shorten(problem.message);
await Bun.write(Bun.stdout, JSON.stringify(response));
