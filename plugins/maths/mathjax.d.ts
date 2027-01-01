// What we use of MathJax, which comes without types.
declare module "mathjax" {
  /** A part of a picture. Only the adaptor looks inside. */
  export type Part = { readonly adaptor: unique symbol };

  export interface Adaptor {
    allAttributes(part: Part): Array<{ name: string; value: string }>;
    childNodes(part: Part): Part[];
    firstChild(part: Part): Part | undefined;
    getAttribute(part: Part, name: string): string | undefined;
    /** Its element's name, or `#text`. */
    kind(part: Part): string;
    removeAttribute(part: Part, name: string): void;
    serializeXML(part: Part): string;
    setAttribute(part: Part, name: string, value: string): void;
    tags(part: Part, name: string): Part[];
    textContent(part: Part): string;
  }

  const MathJax: {
    /** Once it has been set up. */
    config?: { tex?: { macros?: object } };
    init(settings: object): Promise<unknown>;
    startup: { adaptor: Adaptor };
    tex2svgPromise(formula: string, options: { display: boolean }): Promise<Part>;
  };
  export default MathJax;
}
