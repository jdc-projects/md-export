// Sets Mermaid up with the options, and draws diagrams with it.
import "../shared/utc.ts"; // first, as Mermaid must not see the usual dates
import type { InitializeConfig, Mermaid } from "mermaid";
import { mix } from "../shared/colours.ts";
import { isObject, type Paint, type PictureColours, type Problem } from "../shared/messages.ts";
import { width } from "../shared/text.ts";

declare global {
  var mermaid: Mermaid;
}
type Config = Record<string, unknown> & { themeVariables?: object };
export type Options = { theme: string; shadows: boolean; config: Config };

// Not imported, as it is a script that Bun would first have to translate.
// oxlint-disable-next-line eslint/no-eval -- the library's own file, which comes with the plugin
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
} satisfies InitializeConfig;

/** The option for the colours of the design, or Mermaid's own theme without one. */
const OF_DESIGN = "design";
const USUAL = "default";

/** Mermaid's variables for its usual theme, which has more colours than follow from a few. */
const variablesOf = ({ series, main, alert, text, quiet, line, soft }: PictureColours) => {
  const second = series.find(({ colour }) => colour !== main.colour) ?? main;
  const list = (length: number, make: (paint: Paint) => string) =>
    Array.from({ length }, (_, at) => make(series[at % series.length] ?? main));
  const lines = mix(quiet, text, 0.5);
  const paler = (share: number) => mix(main.fill, "#ffffff", 1 - share);
  const numbered = (name: string, colours: string[]) =>
    Object.fromEntries(colours.map((colour, at) => [`${name}${at}`, colour]));
  return {
    primaryColor: main.pale,
    secondaryColor: second.pale,
    tertiaryColor: soft,
    primaryTextColor: text,
    secondaryTextColor: text,
    tertiaryTextColor: text,
    primaryBorderColor: main.clear,
    secondaryBorderColor: second.clear,
    tertiaryBorderColor: line,
    lineColor: lines,
    mainBkg: main.pale,
    clusterBkg: soft,
    clusterBorder: mix(line, quiet, 0.5),
    noteBkgColor: second.pale,
    noteTextColor: text,
    noteBorderColor: second.clear,
    borderColorArray: list(12, ({ clear }) => clear),
    bkgColorArray: list(12, ({ pale }) => pale),
    cScale: list(12, ({ fill }) => fill),
    cScaleInv: list(12, ({ clear }) => clear),
    cScaleLabel: list(12, () => text),
    seriesColorArray: list(12, ({ fill }) => fill),
    plotColorArray: list(12, ({ clear }) => clear),
    git: list(8, ({ clear }) => clear),
    gitInv: list(8, ({ pale }) => pale),
    gitBranchLabel: list(8, ({ on }) => on),
    // Some types of diagram have more of their own.
    canvasItemBkg: main.pale,
    canvasItemBkg3: soft,
    compositeTitleBackground: main.pale,
    sectionBkgColor: soft,
    sectionBkgColor2: soft,
    activeTaskBkgColor: main.fill,
    activeTaskBorderColor: main.clear,
    critBkgColor: alert.fill,
    critBorderColor: alert.clear,
    ...numbered(
      "fillType",
      list(8, ({ pale }) => pale),
    ),
    ...numbered("pie", ["", ...list(12, ({ fill }) => fill)]),
    ...numbered("pieStroke", ["", ...list(12, ({ clear }) => clear)]),
    c4PersonBgColor: paler(0.7),
    c4SystemBgColor: paler(0.47),
    c4ContainerBgColor: paler(0.33),
    c4ComponentBgColor: main.pale,
    // The names of the sets are darker ones of these.
    ...numbered("venn", ["", ...list(8, ({ clear }) => clear)]),
    sequenceNumberColor: "#ffffff",
    quadrant1Fill: main.pale,
    quadrant2Fill: paler(0.13),
    quadrant3Fill: paler(0.09),
    quadrant4Fill: paler(0.04),
    ...numbered(
      "actor",
      list(6, ({ clear }) => clear),
    ),
  };
};

const initialize = (theme: string, config: Config = {}) => {
  const settings: Config = { ...config, ...FIXED, theme };
  mermaid.initialize(settings);
};

/** The warnings for a flowchart that has no mistakes of its own. */
const trySettings = async (config: Config) => {
  const text = `---\nconfig: ${JSON.stringify(config)}\n---\nflowchart LR\n  a`;
  return (await mermaid.render("m", text)).warnings;
};

const themeErrors = async (option: string, theme: string): Promise<Problem[]> => {
  initialize(theme);
  const isUnknown = (await trySettings({})).some(({ code }) => code === "THEME_UNAVAILABLE");
  // `auto` is for pages that can be light or dark.
  return isUnknown || ["", "auto"].includes(theme)
    ? [{ option, message: `unknown theme ${JSON.stringify(theme)}` }]
    : [];
};

const configErrors = async (config: Config) => {
  const names = Object.keys(config);
  // Mermaid only says which settings it reserves when the text of a diagram has them.
  const asText = Object.fromEntries(names.map((name) => [name, null]));
  const reserved = (await trySettings(asText))
    .filter(({ code }) => code === "CONFIG_SECURE_KEY")
    .map(({ path }) => path);
  // Reserved too, but Mermaid only calls it unknown there.
  if (names.includes("fontTables")) reserved.push("fontTables");
  const errors: Problem[] = reserved.map((path): Problem => ({
    option: `config.${path}`,
    message: "cannot be changed",
  }));
  if (names.includes("theme"))
    errors.push({ option: "config.theme", message: "belongs in the option `theme`" });
  // Each type of diagram can have its own.
  for (const [name, section] of Object.entries(config))
    if (isObject(section) && typeof section.theme === "string")
      errors.push(...(await themeErrors(`config.${name}.theme`, section.theme)));
  return errors;
};

/** Whether a diagram, or a config for its type, names a theme. The design's colours would be mixed with that one's. */
const hasTheme = async (source: string, options: Config) => {
  const { config, diagramType } = await mermaid.parse(source);
  // Such as `flowchart` for `flowchart-v2`, and `class` for `classDiagram`.
  const isOfType = ([name]: [string, unknown]) =>
    diagramType.toLowerCase().startsWith(name.toLowerCase());
  const ofType = [config, options].flatMap((all) =>
    Object.entries<unknown>(all)
      .filter(isOfType)
      .map(([, section]) => section),
  );
  return [config, ...ofType].some(
    (section) => isObject(section) && typeof section.theme === "string",
  );
};

/** Gets Mermaid ready for a diagram. */
const asItIs = async (_source: string) => {};
let prepare = asItIs;

/**
 * Applies the options. Gives what is wrong with them, and `possible` warnings, which are only sure to
 * apply to a flowchart.
 */
export const setUp = async (options: Options, colours?: PictureColours | null) => {
  prepare = asItIs;
  const { shadows, config } = options;
  const theme = options.theme === OF_DESIGN ? USUAL : options.theme;
  const errors = await themeErrors("theme", theme);
  const warnings: string[] = [];
  const possible: string[] = [];
  try {
    errors.push(...(await configErrors(config)));
    const { themeVariables } = config;
    const start = (ofDesign: object) =>
      initialize(theme, {
        ...config,
        themeVariables: {
          ...(shadows ? {} : { dropShadow: "none" }),
          ...ofDesign,
          ...themeVariables,
        },
      });
    const ofDesign = options.theme === OF_DESIGN && colours && variablesOf(colours);
    start(ofDesign || {});
    if (ofDesign)
      prepare = async (source) => start((await hasTheme(source, config)) ? {} : ofDesign);
    if (!errors.length)
      for (const { source, message } of await trySettings({}))
        (source === "initialize" ? warnings : possible).push(message);
  } catch (error) {
    errors.push({ option: "config", message: shortMessage(error) });
  }
  return { errors, warnings, possible };
};

/** Mermaid's own errors have one, in a single line. */
const shortMessage = (error: unknown) =>
  String((isObject(error) ? error.shortMessage : undefined) ?? error);

/** A warning or error. Lines count from the diagram's first. */
export type Found = { message: string; line?: number };
type Drawing = { svg: string; warnings: Found[]; error?: undefined } | { error: Found };

/** Gives the SVG and Mermaid's warnings, or an error. */
export const draw = async (source: string, now: number): Promise<Drawing> => {
  try {
    await prepare(source);
    const { svg, warnings } = await mermaid.render("m", source, { now });
    const line = (range?: { start: number }) =>
      range && source.slice(0, range.start).split("\n").length;
    return {
      svg,
      warnings: warnings
        // Old names of warnings that are also given under their new ones.
        .filter(({ code, message }) => !message.startsWith(`${code} is deprecated`))
        .map(({ message, range }): Found => ({ message, line: line(range) })),
    };
  } catch (error) {
    const message =
      isObject(error) && error.code === "UNSUPPORTED_DIAGRAM"
        ? "not a type of diagram that Mermaid knows"
        : shortMessage(error);
    const line = isObject(error) && typeof error.line === "number" ? error.line : undefined;
    return { error: { message, line } };
  }
};
