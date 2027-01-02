/** Whether a change is in the part `3/12` of all. Without a part, each is. */
export const isInPart = (id: string, part: string) => {
  const [at, count] = part.split("/").map(Number);
  return !count || Number(id) % count === at;
};

/** Whether the code makes only Word files, so that no other format has to be made to test it. */
export const isOnlyForWord = (file: string) => /(^|[\\/])plugins[\\/]docx[\\/]/.test(file);
export const ONLY_WORD = { MD_EXPORT_ONLY_WORD: "1" };
