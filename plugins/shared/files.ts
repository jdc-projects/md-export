// The files that a plugin reads. It has to ask md-export for them, which then runs it again.
import { answer, type File, isObject, type Need } from "./messages.ts";

export class Files {
  readonly #given: Record<string, File>;
  readonly #needs = new Map<string, Need>();

  constructor(given: Record<string, File> = {}) {
    this.#given = given;
  }

  /** What is in the file, or nothing if md-export has not been asked for it yet. */
  read<As extends "text" | "mdast">(path: string, as: As): File[As] {
    const file = this.#given[path];
    const content = file?.[as];
    // Text can be there even if it is not good Markdown.
    if (typeof content === "string" || isObject(content)) return content;
    if (file?.error) throw new Error(`${path}: ${file.error}`);
    this.#needs.set(`${as} ${path}`, { path, as });
    return undefined;
  }

  /** Asks for the files that are missing. Without them, `response` may have mistakes that are not in the document. */
  answer(response: Parameters<typeof answer>[0]) {
    const needs = [...this.#needs.values()];
    return answer(needs.length ? { contract: 1, needs } : response);
  }
}
