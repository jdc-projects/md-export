// Loads the add-on that measures and places text. Its source is in ../../crates/md-export-text-addon.

// From the folder of a plugin, as this is in its script.
// oxlint-disable-next-line typescript/no-unsafe-assignment -- Bun cannot import it, and gives no type
const addon: typeof import("./text.node") = require("../shared/text.node");
export const { label, width } = addon;
