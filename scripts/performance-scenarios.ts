import { drawings, long, picture, short, table } from "./performance-documents.ts";

export type Scenario = {
  name: string;
  /** What it converts, for people. */
  about: string;
  /** How long it may take, in seconds, before it counts as a failure. */
  limit: number;
  /** Whether the short version has it. */
  quick?: boolean;
  files: () => Record<string, string | Uint8Array>;
  args: string[];
};

const convert = (to: string) => ["convert", "page.md", "-o", `out/page.${to}`];

const config = (jobs: string[]) => ({ "md-export.yaml": `version: 1\njobs:\n${jobs.join("")}` });
const job = (name: string, files: string, output: string, mode: string) =>
  `  ${name}: { files: ["${files}"], output: ${output}, mode: ${mode} }\n`;

const DRAWN = "version: 1\nplugins: { charts: { enabled: true }, maths: { enabled: true } }\n";

const each = (count: number, format: string): Omit<Scenario, "name" | "limit"> => ({
  about: `${count.toLocaleString("en")} short files, each to ${format === "html" ? "HTML" : "PDF"}`,
  files: () => ({
    ...short(count),
    ...config([
      `  all: { files: ["files/**/*.md"], output: out, mode: files, format: ${format} }\n`,
    ]),
  }),
  args: ["run", "all"],
});

const FORMATS = { pdf: "PDF", docx: "Word", html: "HTML", png: "an image" };

const small = Object.entries(FORMATS).map(([to, format]) => ({
  name: `small-${to}`,
  about: `One page to ${format}`,
  limit: 60,
  quick: true,
  files: () => ({ "page.md": long(1) }),
  args: convert(to),
}));

const book = Object.entries(FORMATS)
  .filter(([to]) => to !== "png") // an image cannot be that high
  .map(([to, format]) => ({
    name: `long-${to}`,
    about: `300 chapters to ${format}`,
    limit: 300,
    files: () => ({ "page.md": long(300) }),
    args: convert(to),
  }));

const pictures = Object.entries(FORMATS)
  .filter(([to]) => to !== "png")
  .map(([to, format]) => ({
    name: to === "pdf" ? "pictures" : `pictures-${to}`, // the first is older
    about: `10 pictures of 12 megapixels to ${format}`,
    limit: 300,
    files: () => {
      const files: Record<string, string | Uint8Array> = {};
      let page = "# Pictures\n";
      for (let at = 0; at < 10; at++) {
        files[`${at}.png`] = picture(4000, 3000, at);
        page += `\n![A picture](${at}.png)\n`;
      }
      return { ...files, "page.md": page };
    },
    args: convert(to),
  }));

export const SCENARIOS: Scenario[] = [
  ...small,
  ...book,
  {
    name: "table",
    about: "A table of 1,000 rows to PDF",
    limit: 300,
    files: () => ({ "page.md": table(1000) }),
    args: convert("pdf"),
  },
  {
    name: "drawings",
    about: "20 each of diagrams, charts and formulas to PDF",
    limit: 120,
    quick: true,
    files: () => ({ "page.md": drawings(20), "md-export.yaml": DRAWN }),
    args: convert("pdf"),
  },
  {
    name: "many-drawings",
    about: "200 each of diagrams, charts and formulas to PDF",
    limit: 300,
    files: () => ({ "page.md": drawings(200), "md-export.yaml": DRAWN }),
    args: convert("pdf"),
  },
  ...pictures,
  { name: "files", limit: 120, quick: true, ...each(100, "html") },
  { name: "files-pdf", limit: 300, ...each(100, "pdf") },
  { name: "huge", limit: 600, ...each(2000, "html") },
  {
    name: "combined",
    about: "1,000 short files as one PDF",
    limit: 600,
    files: () => ({
      ...short(1000),
      ...config([job("all", "files/**/*.md", "out/book.pdf", "combined")]),
    }),
    args: ["run", "all"],
  },
  {
    name: "jobs",
    about: "20 jobs, each of 4 short files as one PDF",
    limit: 300,
    files: () => ({
      ...short(100),
      ...config(
        Array.from({ length: 20 }, (_, at) => {
          const tens = String(Math.floor(at / 2)).padStart(4, "0");
          const units = at % 2 === 0 ? "[1-4]" : "[5-8]";
          return job(`job-${at}`, `files/0/${tens}${units}.md`, `out/${at}.pdf`, "combined");
        }),
      ),
    }),
    args: [],
  },
];
