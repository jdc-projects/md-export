// Sets Mermaid up with the options, and draws diagrams with it.
import "../shared/utc.ts"; // first, as Mermaid must not see the usual dates
import type { InitializeConfig, Mermaid } from "mermaid";
import { clear, inkOn, mix, type PictureColours, tint } from "../shared/colours.ts";
import { isObject, type Problem } from "../shared/messages.ts";
import { width } from "../shared/text.ts";

declare global {
  var mermaid: Mermaid;
}
type Config = Record<string, unknown> & { themeVariables?: object };
export type Options = { theme: string; shadows: boolean; config: Config };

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
} satisfies InitializeConfig;

/** The option for the colours of the design, or Mermaid's own theme without one. */
const OF_DESIGN = "design";
const USUAL = "default";

/** Mermaid's variables for its usual theme, which has more colours than follow from a few. */
const variablesOf = ({ series, main, text, quiet, line, soft }: PictureColours) => {
  const second = series.find((colour) => colour !== main) ?? main;
  const list = (length: number, make: (colour: string) => string) =>
    Array.from({ length }, (_, at) => make(series[at % series.length] ?? main));
  const lines = mix(quiet, text, 0.5);
  const pale = (colour: string) => tint(colour, text, 0.1);
  const fill = (colour: string) => tint(colour, text, 0.45);
  const numbered = (name: string, colours: string[]) =>
    Object.fromEntries(colours.map((colour, at) => [`${name}${at}`, colour]));
  return {
    primaryColor: pale(main),
    secondaryColor: pale(second),
    tertiaryColor: soft,
    primaryTextColor: text,
    secondaryTextColor: text,
    tertiaryTextColor: text,
    primaryBorderColor: main,
    secondaryBorderColor: second,
    tertiaryBorderColor: line,
    lineColor: lines,
    mainBkg: pale(main),
    clusterBkg: soft,
    clusterBorder: mix(line, quiet, 0.5),
    noteBkgColor: pale(second),
    noteTextColor: text,
    noteBorderColor: second,
    borderColorArray: list(12, (colour) => colour),
    bkgColorArray: list(12, pale),
    cScale: list(12, fill),
    cScaleInv: list(12, (colour) => colour),
    cScaleLabel: list(12, () => text),
    seriesColorArray: list(12, fill),
    plotColorArray: list(12, (colour) => colour),
    git: list(8, (colour) => colour),
    gitInv: list(8, pale),
    gitBranchLabel: list(8, inkOn),
    // Some types of diagram have more of their own.
    canvasItemBkg: pale(main),
    canvasItemBkg3: soft,
    compositeTitleBackground: pale(main),
    sectionBkgColor: soft,
    sectionBkgColor2: soft,
    activeTaskBkgColor: fill(main),
    activeTaskBorderColor: main,
    critBkgColor: tint("#e5484d", text, 0.45),
    critBorderColor: "#c62f36",
    ...numbered("fillType", list(8, pale)),
    ...Object.fromEntries(
      list(12, fill).flatMap((colour, at) => [
        [`pie${at + 1}`, colour],
        [`pieStroke${at + 1}`, series[at % series.length]],
      ]),
    ),
    c4PersonBgColor: tint(main, text, 0.31),
    c4SystemBgColor: tint(main, text, 0.21),
    c4ContainerBgColor: tint(main, text, 0.15),
    c4ComponentBgColor: tint(main, text, 0.1),
    // The names of the sets are darker ones of these.
    ...Object.fromEntries(list(8, clear).map((colour, at) => [`venn${at + 1}`, colour])),
    sequenceNumberColor: inkOn(lines),
    quadrant1Fill: pale(main),
    quadrant2Fill: tint(main, text, 0.06),
    quadrant3Fill: tint(main, text, 0.04),
    quadrant4Fill: tint(main, text, 0.02),
    ...numbered(
      "actor",
      list(6, (colour) => colour),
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
  const { config = {}, diagramType } = await mermaid.parse(source);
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
let prepare = async (_source: string) => {};

/**
 * Applies the options. Gives what is wrong with them, and `possible` warnings, which are only sure to
 * apply to a flowchart.
 */
export const setUp = async (options: Options, colours?: PictureColours) => {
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
