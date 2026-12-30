// Writes the emoji for names such as :tada:, by GitHub's list and rules.
import { nameToEmoji } from "gemoji";
import { answer, readRequest, withFields } from "../shared/messages.ts";

const { nodes } = await readRequest<"text">();

/** A colon can end one name and start the next, as long as it is of no emoji: `:nope:tada:` has one. */
const NAME = /:([\w+-]+)(?=:)/g;
/** GitHub leaves addresses alone, which are links by now. */
const ADDRESS = /^(https?:\/\/|www\.)\S+$/i;

const replace = (text: string) => {
  let done = "";
  let from = 0;
  for (const { index, 0: found, 1: name = "" } of text.matchAll(NAME)) {
    const emoji = Object.hasOwn(nameToEmoji, name) ? nameToEmoji[name] : undefined;
    if (index < from || !emoji) continue;
    done += text.slice(from, index) + emoji;
    from = index + found.length + 1;
  }
  return done + text.slice(from);
};

const replacements = nodes.map(({ id, node }) => {
  const value = ADDRESS.test(node.value) ? node.value : replace(node.value);
  return { id, nodes: [withFields(node, { value })] };
});
await answer({ contract: 1, replacements });
