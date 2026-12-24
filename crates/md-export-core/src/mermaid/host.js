// Checks the options, and gives the function that Rust calls for each diagram.
// `measure` gives a text's width in ems.
async (options, date, measure) => {
  const BOLD = 1;
  const ITALIC = 2;
  const MONO = 4;
  const SMALLER = 8 | 16; // subscript and superscript
  const mermaid = globalThis.mermaid.default ?? globalThis.mermaid;
  const fixed = {
    theme: options.theme,
    startOnLoad: false,
    deterministic: false, // it would override the measurer
    output: { cssVariables: false }, // Typst cannot draw them
    measurer: {
      id: "md-export",
      width(text, font, style) {
        const size = style & SMALLER ? font.size / 1.2 : font.size;
        const bold = font.weight >= 600 || (style & BOLD) !== 0;
        return (
          size * measure(text, font.family, (style & MONO) !== 0, bold, (style & ITALIC) !== 0)
        );
      },
      // Arimo's, which are Arial's.
      metrics: ({ size }) => ({
        ascent: size * 0.905,
        descent: size * 0.212,
        lineHeight: size * 1.149,
      }),
    },
  };
  const now = Date.parse(date);
  const sample = async (config) => {
    const text = `---\nconfig: ${JSON.stringify(config)}\n---\nflowchart LR\n  a`;
    return (await mermaid.render("m", text, { now })).warnings;
  };

  const errors = [];
  const refuse = (option, message) => errors.push({ option, message });
  const checkTheme = async (option, theme) => {
    mermaid.initialize({ ...fixed, theme });
    const isUnknown = (await sample({})).some(({ code }) => code === "THEME_UNAVAILABLE");
    // `auto` is for pages that can be light or dark.
    if (isUnknown || ["", "auto"].includes(theme))
      refuse(option, `unknown theme ${JSON.stringify(theme)}`);
  };
  const isOutOfMemory = (error) => error === null || /out of memory/.test(error);

  await checkTheme("theme", options.theme);
  // What is wrong with the config itself, and what is only sure to be for a flowchart.
  const warnings = [];
  const possible = [];
  try {
    // Mermaid only says which settings it reserves when the text of a diagram has them.
    const names = Object.keys(options.config);
    for (const { code, path } of await sample(
      Object.fromEntries(names.map((name) => [name, null])),
    ))
      if (code === "CONFIG_SECURE_KEY") refuse(`config.${path}`, "cannot be changed");
    // Reserved too, but Mermaid only calls it unknown there.
    if (names.includes("fontTables")) refuse("config.fontTables", "cannot be changed");
    if (names.includes("theme")) refuse("config.theme", "belongs in the option `theme`");
    // Each type of diagram can have its own.
    for (const [name, section] of Object.entries(options.config))
      if (typeof section?.theme === "string")
        await checkTheme(`config.${name}.theme`, section.theme);

    const themeVariables = options.config.themeVariables;
    mermaid.initialize({
      ...options.config,
      themeVariables: options.shadows ? themeVariables : { dropShadow: "none", ...themeVariables },
      ...fixed,
    });
    // The sample has no mistakes of its own.
    if (!errors.length)
      for (const { source, message } of await sample({}))
        (source === "initialize" ? warnings : possible).push(message);
  } catch (error) {
    if (isOutOfMemory(error)) throw "out of memory";
    refuse("config", String(error?.shortMessage ?? error));
  }

  const given = new Set(warnings);
  const draw = async (source) => {
    const line = (offset) => source.slice(0, offset).split("\n").length;
    try {
      const { svg, warnings: found } = await mermaid.render("m", source, { now });
      const once = JSON.stringify({
        svg,
        warnings: found
          .filter(({ message }) => !given.has(message))
          // Old names of warnings that are also given under their new ones.
          .filter(({ code, message }) => !message.startsWith(`${code} is deprecated`))
          .map(({ message, range }) => ({ message, line: range && line(range.start) })),
      });
      // The config is to blame for these too, so one diagram is enough.
      for (const { message } of found) if (possible.includes(message)) given.add(message);
      return once;
    } catch (error) {
      // Without the memory for an error, the engine throws null.
      const cause = error?.cause === undefined ? error : error.cause;
      if (cause === null || (error.code !== "SYNTAX" && isOutOfMemory(cause)))
        throw "out of memory";
      const unknown = error.code === "UNSUPPORTED_DIAGRAM";
      return JSON.stringify({
        error: {
          message: unknown
            ? "not a type of diagram that Mermaid knows"
            : String(error.shortMessage ?? error),
          line: error.line,
        },
      });
    }
  };
  return [
    JSON.stringify({
      errors,
      warnings: warnings.map((message) => ({ option: "config", message })),
      possible: possible.map((message) => ({
        option: "config",
        message: `in a flowchart: ${message}`,
      })),
    }),
    draw,
  ];
};
