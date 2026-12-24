const { nodes } = await Bun.stdin.json();
const replacements = nodes.map(({ id, node }) => ({
  id,
  nodes: [{ type: "paragraph", children: [{ type: "text", value: `Echo: ${node.value}` }] }],
}));
console.log(JSON.stringify({ contract: 1, replacements, assets: {}, errors: [], warnings: [] }));
