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

  // Mermaid only says which settings it reserves when the text of a diagram has them.
  mermaid.initialize(fixed);
  const names = Object.keys(options.config);
  const refused = await sample(Object.fromEntries(names.map((name) => [name, null])));
  const errors = refused
    .filter(({ code }) => code === "CONFIG_SECURE_KEY")
    .map(({ path }) => ({ option: `config.${path}`, message: "cannot be changed" }));
  if (names.includes("theme"))
    errors.push({ option: "config.theme", message: "belongs in the option `theme`" });
  // `auto` is for pages that can be light or dark.
  const isUnknown = refused.some(({ code }) => code === "THEME_UNAVAILABLE");
  if (isUnknown || ["", "auto"].includes(options.theme))
    errors.push({ option: "theme", message: `unknown theme ${JSON.stringify(options.theme)}` });

  const themeVariables = options.config.themeVariables;
  mermaid.initialize({
    ...options.config,
    themeVariables: options.shadows ? themeVariables : { dropShadow: "none", ...themeVariables },
    ...fixed,
  });
  const isAboutOptions = ({ source }) => source === "initialize";
  const warnings = (errors.length ? [] : await sample({}))
    .filter(isAboutOptions)
    .map(({ message }) => ({ option: "config", message }));

  const draw = async (source) => {
    const line = (offset) => source.slice(0, offset).split("\n").length;
    try {
      const { svg, warnings } = await mermaid.render("m", source, { now });
      return JSON.stringify({
        svg,
        warnings: warnings
          .filter((warning) => !isAboutOptions(warning))
          // Old names of warnings that are also given under their new ones.
          .filter(({ code, message }) => !message.startsWith(`${code} is deprecated`))
          .map(({ message, range }) => ({ message, line: range && line(range.start) })),
      });
    } catch (error) {
      // Without the memory for an error, the engine throws null.
      const cause = error?.cause === undefined ? error : error.cause;
      if (cause === null || (error.code !== "SYNTAX" && /out of memory/.test(cause)))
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
  return [JSON.stringify({ errors, warnings }), draw];
};
