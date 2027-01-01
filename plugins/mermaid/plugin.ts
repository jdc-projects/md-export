// Reads a transform request from stdin, and writes the answer to stdout.
import { type Asset, type Problem, type Replacement, serve } from "../shared/messages.ts";
import { addPicture } from "../shared/pictures.ts";
import { label } from "../shared/text.ts";
import { draw, type Found, type Options, setUp } from "./host.ts";

const LONGEST_MESSAGE = 300; // longer ones may quote much of the diagram

const shorten = (message: string) => {
  const characters = [...message.trim().replace(/\s+/g, " ")];
  return characters.length <= LONGEST_MESSAGE
    ? characters.join("")
    : characters.slice(0, LONGEST_MESSAGE).join("") + "…";
};

await serve<"code", Options>(async ({ options, date, nodes, design }) => {
  const { errors, possible, ...given } = await setUp(options, design?.pictures);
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
    const image = addPicture(assets, id, label(drawing.svg));
    replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });

    const fresh = drawing.warnings.filter(({ message }) => !seen.has(message));
    warnings.push(...fresh.map(problem));
    for (const { message } of fresh) if (possible.includes(message)) seen.add(message);
  }

  for (const problem of [...errors, ...warnings]) problem.message = shorten(problem.message);
  return { contract: 1, replacements, assets, errors, warnings };
});
