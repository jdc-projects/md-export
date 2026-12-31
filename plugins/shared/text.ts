// Loads the add-on that measures and places text. Its source is in ../../crates/md-export-text-addon.

// oxlint-disable-next-line typescript/no-unsafe-assignment -- Bun cannot import it, and gives no type
const addon: typeof import("./text.node") = require("./text.node");
export const { label, width } = addon;
