import { createInterface } from "node:readline";

const teal = { light: "#0f766e", dark: "#5eead4" };

const text = (value, look) => ({ type: "text", value: String(value), data: { look } });
const paragraph = (...children) => ({ type: "paragraph", children });
const box = (data, children) => ({ type: "containerDirective", name: "card", data, children });

/** The text of a setting, so that a mistake is an error and not "undefined" in the document. */
const read = (settings, name) => {
  const value = settings?.[name] ?? "";
  if (value === "" || typeof value === "object") throw new Error(`needs a text for ${name}`);
  return String(value);
};

const card = (settings) =>
  box({ look: { border: "line" } }, [
    paragraph(text(read(settings, "figure"), { size: 2.5, colour: teal })),
    paragraph(text(read(settings, "label"), { size: 0.85, colour: "quiet" })),
    paragraph(text(read(settings, "text"))),
  ]);

for await (const line of createInterface({ input: process.stdin })) {
  const { nodes } = JSON.parse(line);
  const replacements = [];
  const errors = [];
  for (const { id, node } of nodes) {
    try {
      const cards = Bun.YAML.parse(node.value);
      if (!Array.isArray(cards) || !cards.length) throw new Error("needs a list of cards");
      replacements.push({ id, nodes: [box({ columns: [1, 1, 1] }, cards.map(card))] });
    } catch (error) {
      errors.push({ id, message: error.message });
    }
  }
  console.log(JSON.stringify({ contract: 1, replacements, errors }));
}
