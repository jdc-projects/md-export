// Reads a transform request from stdin, and writes the answer to stdout.
import {
  answer,
  type Asset,
  type NewNode,
  type Problem,
  readRequest,
  type Replacement,
} from "../shared/messages.ts";
import { pictureColours } from "../shared/colours.ts";
import { label } from "../shared/text.ts";
import { draw, type Found, type Options, setUp } from "./host.ts";

const LONGEST_MESSAGE = 300; // longer ones may quote much of the diagram

const shorten = (message: string) => {
  const characters = [...message.trim().replace(/\s+/g, " ")];
  return characters.length <= LONGEST_MESSAGE
    ? characters.join("")
    : characters.slice(0, LONGEST_MESSAGE).join("") + "…";
};

const { options, date, nodes, design } = await readRequest<"code", Options>();
const { errors, possible, ...given } = await setUp(options, pictureColours(design));
const ofConfig = (message: string): Problem => ({ option: "config", message });
const warnings = given.warnings.map(ofConfig);
const replacements: Replacement[] = [];
const assets: Record<string, Asset> = {};

// Without diagrams, nothing else would show these.
if (!nodes.length)
  warnings.push(...possible.map((message) => ofConfig(`in a flowchart: ${message}`)));

// Each diagram repeats those about the config, but one is enough.
const seen = new Set(given.warnings);
const now = Date.parse(date);
for (const { id, node } of errors.length ? [] : nodes) {
  const first = node.position?.start.line ?? 1;
  console.error(`diagram on line ${first}`); // shown if md-export has to stop this, or it crashes
  const problem = ({ message, line }: Found): Problem => ({
    id,
    message,
    line: line && first + line,
  });
  const drawing = await draw(node.value, now);
  if (drawing.error) {
    errors.push(problem(drawing.error));
    continue;
  }
  const { svg, alt } = label(drawing.svg);
  assets[id] = { type: "image/svg+xml", data: Buffer.from(svg).toString("base64") };
  const image: NewNode = { type: "image", url: `asset:${id}`, alt };
  replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });

  const fresh = drawing.warnings.filter(({ message }) => !seen.has(message));
  warnings.push(...fresh.map(problem));
  for (const { message } of fresh) if (possible.includes(message)) seen.add(message);
}

for (const problem of [...errors, ...warnings]) problem.message = shorten(problem.message);
await answer({ contract: 1, replacements, assets, errors, warnings });
