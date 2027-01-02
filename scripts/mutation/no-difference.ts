type Known = {
  why: string;
  file: string;
  /** As it is in `missed.txt` after the line and column. */
  change: RegExp;
  /** The line that it is on, if the change does not say enough. */
  line?: RegExp;
};

/** What only TypeScript needs, in place of something that is always there. */
const always = (
  file: string,
  line: RegExp,
  change = /^(ArrayDeclaration|StringLiteral): (\[\]|"") -> /,
): Known => ({
  why: "only TypeScript needs what stands for something that is always there",
  file: `plugins/${file}`,
  change,
  line,
});

/** Changes that nobody could notice, each with the reason. */
export const NO_DIFFERENCE: Known[] = [
  {
    why: "it is for a mistake of our own, or of the library, that no document leads to",
    file: "plugins/docx/archive.ts",
    change: /another archive|!== (ENTRY|FILE|END) -> false$/,
  },
  {
    why: "it only decides how much memory is in use between documents",
    file: "plugins/docx/prepared.ts",
    change: /LARGE|program\.stdin\.end|#running \?\?= start/,
  },
  {
    why: "the program of the PDF renderer always says both",
    file: "plugins/docx/prepared.ts",
    change: /^ArrayDeclaration: \[\] -> /,
  },
  {
    why: "bookmarks only need numbers that differ",
    file: "plugins/docx/contents.ts",
    change: /#next\+\+/,
  },
  {
    why: "only a link leads to a place, so nothing else has the same one",
    file: "plugins/docx/contents.ts",
    change: /node\.type === "link" -> true$/,
  },
  {
    why: "the list itself has no depth, so it counts for nothing among the headings",
    file: "plugins/docx/contents.ts",
    change: /place\.type === "heading" -> true$/,
  },
  always("docx/blocks.ts", /if \(!first\) return \[\]/, /-> (false|\["Stryker was here"\])$/),
  always("docx/contents.ts", /\?\? \[\]/),
  always("docx/look.ts", /\?\? \[\]/),
  always("docx/notes.ts", /\?\? \[\]/),
  always("docx/pictures.ts", /!picture|no picture/, /!picture -> false$|no picture/),
  always("docx/tables.ts", /\?\? (\[\]|"")|first = ""/),
  always("docx/write.ts", /\?\? (\[\]|"Heading6")/, /^ArrayDeclaration|"Heading6"/),
  always("docx/write/lists.ts", /\?\? \[\]/),
  always("docx/styles.ts", /^  none: \[\]/),
  always("docx/text.ts", /SCRIPTS\.includes/, /-> "Stryker was here!"$|!== null -> true$/),
  always(
    "docx/write.ts",
    /notes\[name\]|data\?\.number|"children" in first/,
    /^OptionalChaining|: "children" in first -> true$/,
  ),
  always("docx/write.ts", /!\("paragraph" in block\)\) return block/, /-> false$/),
  always("docx/write.ts", /this\.turn\(false\)/, /false -> true$/),
  always(
    "docx/write.ts",
    /node\.type === "heading" && node\.depth/,
    /: node\.type === "heading" -> true$/,
  ),
  always("docx/write/boxes.ts", /children\[0\]\?\.type/, /^OptionalChaining/),
  always("docx/write/boxes.ts", /data\?\.columns\?\.length/, /"containerDirective" -> true$/),
  always(
    "docx/write/lists.ts",
    /top\?\.|^ +head &&$/,
    /^OptionalChaining|"paragraph" in head -> true$/,
  ),
  always("docx/write/lists.ts", /return drawItem/, /"listItem" -> ""$/),
  always("docx/write/running.ts", /theme\.edge\(band\.bar/, /^OptionalChaining/),
  always(
    "docx/write/text.ts",
    /numberIn\(|beside = ""|count\?\.byChapter/,
    /^OptionalChaining|^StringLiteral/,
  ),
  {
    why: "what fits exactly is as wide either way",
    file: "plugins/docx/tables.ts",
    change: />= room -> .*> room$|<= width -> .*< width$/,
  },
  {
    why: "what is no language has no script and no region either way",
    file: "plugins/docx/text.ts",
    change: /^BlockStatement: \{ return undefined; \} -> \{\}$/,
  },
  {
    why: "without a language there is no region either way",
    file: "plugins/docx/styles.ts",
    change: /language === null -> false$/,
  },
  always("docx/archive.ts", /const length = /, /\?\? 0 -> /),
  {
    why: "what md-export shows of a plugin that fails has the code around it, and so this text",
    file: "plugins/docx/fonts.ts",
    change: /not a font that works/,
  },
  {
    why: "it then looks at what is before the first name too, which is never one",
    file: "plugins/docx/fonts.ts",
    change: /table \+ 6 -> table - 6$/,
  },
  {
    why: "the library leaves out what these are for: a comment, and other notes on a file",
    file: "plugins/docx/archive.ts",
    change: /\(extra \?\? 0\)|readUInt16LE\(start \+ 28\)/,
  },
  {
    why: "it only decides how much room there is, and the other way counts a little more",
    file: "plugins/docx/archive.ts",
    change: /"base64" -> ""/,
    line: /byteLength/,
  },
  {
    why: "it only decides which files are read to see if they are pictures",
    file: "plugins/docx/archive.ts",
    change: /"word\/media\/"/,
  },
  {
    why: "the names of lists only need to differ, and each may be made again",
    file: "plugins/docx/lists.ts",
    change:
      /"_" -> |"bullet" -> ""$|"-" -> |-headings`|#shapes\.has|#count\+\+|^ConditionalExpression: ordered -> true$/,
  },
  {
    why: "no block of another kind gets there",
    file: "plugins/docx/write.ts",
    change: /is no block/,
  },
  {
    why: "a side is either the top or not",
    file: "plugins/docx/plugin.ts",
    change: /"bottom" -> ""$/,
  },
  {
    why: "the computers that the tests of changes run on are not on Windows",
    file: "plugins/docx/prepared.ts",
    change: /"\.exe"|"win32"/,
  },
  {
    why: "the library's own line under text is the same",
    file: "plugins/docx/styles.ts",
    change: /UnderlineType\.SINGLE \} -> \{\}$/,
  },
  {
    why: "it is only a name for no look at all",
    file: "plugins/docx/styles.ts",
    change: /^StringLiteral: "" -> /,
    line: /JSON\.stringify\(\[box, own\]\)/,
  },
  {
    why: "md-export says the same of a plugin that ends without an answer",
    file: "plugins/docx/prepared.ts",
    change: /process\.exit\(1\)|^ConditionalExpression: done -> false$/,
  },
  {
    why: "whoever reads the message sees only that the font does not work",
    file: "plugins/docx/fonts.ts",
    change: /`no \$\{name\}`|entry === undefined -> false$/,
  },
];
