/** `colour` with `share` of `other` in it. */
export const mix = (colour: string, other: string, share: number) => {
  const parts = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  const others = parts(other);
  const mixed = parts(colour).map((part, at) => part + ((others[at] ?? 0) - part) * share);
  return `#${mixed.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;
};
