// Sets Mermaid up with the options, and draws diagrams with it.
import "../shared/utc.js"; // first, as Mermaid must not see the usual dates
const { width } = require("../shared/text.node");

// Not imported, as it is a script that Bun would first have to translate.
(0, eval)(await Bun.file(`${import.meta.dir}/mermaid.min.js`).text());
const { mermaid } = globalThis;

const BOLD = 1;
const ITALIC = 2;
const MONO = 4;
const SMALLER = 8 | 16; // subscript and superscript

const FIXED = {
  startOnLoad: false,
  deterministic: false, // it would override the measurer
  output: { cssVariables: false }, // Typst cannot draw them
  measurer: {
    id: "md-export",
    width(text, font, style) {
      const size = style & SMALLER ? font.size / 1.2 : font.size;
      const bold = font.weight >= 600 || (style & BOLD) !== 0;
      return size * width(text, font.family, (style & MONO) !== 0, bold, (style & ITALIC) !== 0);
    },
    // Arimo's, which are Arial's.
    metrics: ({ size }) => ({
      ascent: size * 0.905,
      descent: size * 0.212,
      lineHeight: size * 1.149,
    }),
  },
};

/** The warnings for a flowchart that has no mistakes of its own. */
const trySettings = async (config) => {
  const text = `---\nconfig: ${JSON.stringify(config)}\n---\nflowchart LR\n  a`;
  return (await mermaid.render("m", text)).warnings;
};

const themeErrors = async (option, theme) => {
  mermaid.initialize({ ...FIXED, theme });
  const isUnknown = (await trySettings({})).some(({ code }) => code === "THEME_UNAVAILABLE");
  // `auto` is for pages that can be light or dark.
  return isUnknown || ["", "auto"].includes(theme)
    ? [{ option, message: `unknown theme ${JSON.stringify(theme)}` }]
    : [];
};

const configErrors = async (config) => {
  const names = Object.keys(config);
  // Mermaid only says which settings it reserves when the text of a diagram has them.
  const asText = Object.fromEntries(names.map((name) => [name, null]));
  const reserved = (await trySettings(asText))
    .filter(({ code }) => code === "CONFIG_SECURE_KEY")
    .map(({ path }) => path);
  // Reserved too, but Mermaid only calls it unknown there.
  if (names.includes("fontTables")) reserved.push("fontTables");
  const errors = reserved.map((path) => ({
    option: `config.${path}`,
    message: "cannot be changed",
  }));
  if (names.includes("theme"))
    errors.push({ option: "config.theme", message: "belongs in the option `theme`" });
  // Each type of diagram can have its own.
  for (const [name, section] of Object.entries(config))
    if (typeof section?.theme === "string")
      errors.push(...(await themeErrors(`config.${name}.theme`, section.theme)));
  return errors;
};

/**
 * Applies the options. Gives what is wrong with them, and `possible` warnings, which are only sure to
 * apply to a flowchart.
 */
export const setUp = async ({ theme, shadows, config }) => {
  const errors = await themeErrors("theme", theme);
  const warnings = [];
  const possible = [];
  try {
    errors.push(...(await configErrors(config)));
    const { themeVariables } = config;
    mermaid.initialize({
      ...config,
      themeVariables: shadows ? themeVariables : { dropShadow: "none", ...themeVariables },
      ...FIXED,
      theme,
    });
    if (!errors.length)
      for (const { source, message } of await trySettings({}))
        (source === "initialize" ? warnings : possible).push(message);
  } catch (error) {
    errors.push({ option: "config", message: String(error?.shortMessage ?? error) });
  }
  return { errors, warnings, possible };
};

/** Gives the SVG and Mermaid's warnings, or an error. Lines count from the diagram's first. */
export const draw = async (source, now) => {
  try {
    const { svg, warnings } = await mermaid.render("m", source, { now });
    const line = (range) => range && source.slice(0, range.start).split("\n").length;
    return {
      svg,
      warnings: warnings
        // Old names of warnings that are also given under their new ones.
        .filter(({ code, message }) => !message.startsWith(`${code} is deprecated`))
        .map(({ message, range }) => ({ message, line: line(range) })),
    };
  } catch (error) {
    const message =
      error?.code === "UNSUPPORTED_DIAGRAM"
        ? "not a type of diagram that Mermaid knows"
        : String(error?.shortMessage ?? error);
    return { error: { message, line: error?.line } };
  }
};
