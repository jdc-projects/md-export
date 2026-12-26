// Reads a transform request from stdin, and writes the answer to stdout.
import { draw, setUp } from "./host.js";
const { label } = require("../shared/text.node");

const LONGEST_MESSAGE = 300; // longer ones may quote much of the diagram

const shorten = (message) => {
  const characters = [...message.trim().replace(/\s+/g, " ")];
  return characters.length <= LONGEST_MESSAGE
    ? characters.join("")
    : characters.slice(0, LONGEST_MESSAGE).join("") + "…";
};

const { options, date, nodes } = await Bun.stdin.json();
const { errors, warnings, possible } = await setUp(options);
const ofConfig = (message) => ({ option: "config", message });
const response = {
  contract: 1,
  replacements: [],
  assets: {},
  errors,
  warnings: warnings.map(ofConfig),
};

// Without diagrams, nothing else would show these.
if (!nodes.length)
  response.warnings.push(...possible.map((message) => ofConfig(`in a flowchart: ${message}`)));

// Each diagram repeats those about the config, but one is enough.
const given = new Set(warnings);
const now = Date.parse(date);
for (const { id, node } of errors.length ? [] : nodes) {
  const first = node.position?.start.line ?? 1;
  console.error(`diagram on line ${first}`); // shown if md-export has to stop this, or it crashes
  const problem = ({ message, line }) => ({ id, message, line: line && first + line });
  const drawing = await draw(node.value, now);
  if (drawing.error) {
    response.errors.push(problem(drawing.error));
    continue;
  }
  const { svg, alt } = label(drawing.svg);
  response.assets[id] = { type: "image/svg+xml", data: Buffer.from(svg).toString("base64") };
  const image = { type: "image", url: `asset:${id}`, alt };
  response.replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });

  const fresh = drawing.warnings.filter(({ message }) => !given.has(message));
  response.warnings.push(...fresh.map(problem));
  for (const { message } of fresh) if (possible.includes(message)) given.add(message);
}

for (const problem of [...response.errors, ...response.warnings])
  problem.message = shorten(problem.message);
await Bun.write(Bun.stdout, JSON.stringify(response));
