// Made from the JSON Schema of the same name, by `mise run approve`.

/** What a renderer answers: the file, its pages, or errors. */
export type RenderResponse = {
  contract: 1;
  /** The file, in base64. */
  output?: string;
  /** Instead of `output`, a file in base64 for each page. */
  pages?: Array<Page>;
  errors?: Array<Problem>;
  warnings?: Array<Problem>;
};

export type Page = string;

/** An error or a warning. A transform's error needs an ID or an option. */
export type Problem = {
  /** The node it is about. */
  id?: string | null;
  /** The option with a bad value, dotted if it is inside a table. Stops the conversion. */
  option?: string | null;
  message: string;
  /** In `file`; by default the node's first. */
  line?: number | null;
  /** By default the node's own. */
  file?: string | null;
};
