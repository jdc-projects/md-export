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
    change: /place\.type === "heading" -> true$|-> places\.slice\(at\)$/,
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
    why: "a font that is not known is measured as if it were sans-serif",
    file: "plugins/charts/vega.ts",
    change: /^StringLiteral: "sans-serif" -> ""$/,
  },
  {
    why: "Vega gives each error in one piece",
    file: "plugins/charts/vega.ts",
    change: /^StringLiteral: " " -> ""$/,
    line: /parts\.join/,
  },
  {
    why: "the start of a line is never wider than all of it",
    file: "plugins/docx/tables.ts",
    change: /lines\.slice\(0, -1\) -> lines$/,
  },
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
  always("docx/prepared.ts", /if \(picture\) /, /: picture -> true$/),
  always("callouts/plugin.ts", /const \[line, type, after\]/),
  always(
    "callouts/plugin.ts",
    /text\?\.type|shift\(\)\?\.type|content\?\.length/,
    /^OptionalChaining/,
  ),
  always("callouts/plugin.ts", /const title = name && /, /name \|\| Object|: name && .* -> true$/),
  always("charts/plugin.ts", /files\.read\(/),
  always("charts/vega.ts", /items = \[\]/),
  always("contents/plugin.ts", /heading\.data\?\.id/, /^OptionalChaining|^StringLiteral/),
  always("emoji/plugin.ts", /1: name = ""/),
  always("includes/plugin.ts", /\.exec\(line\)/, /^OptionalChaining|^StringLiteral/),
  always("maths/plugin.ts", /transform \?\? ""/),
  always("maths/plugin.ts", /config\?\.tex|first = ""/, /^OptionalChaining|^StringLiteral/),
  always("maths/svg.ts", /text = ""|name = "", list = ""|command = "", list = ""|get\("d"\)/),
  always("maths/svg.ts", /new Error\(`MathJax /, /^StringLiteral/),
  always("numbering/plugin.ts", /^ +: "";$/),
  always("qr/plugin.ts", /colour\.match/),
  always("shared/settings.ts", /\[first = ""\]/),
  always(
    "tables/plugin.ts",
    /found\[1\] \?\? ""|cells\[index\] \?\? ""|row\[index\] \?\? ""|row\.get\(name\) \?\? ""/,
  ),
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
  {
    why: "the first of these, which is all that it changes, is not used",
    file: "plugins/charts/vega.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /\.exec\(.*\?\? \[\]/,
  },
  {
    why: "the first of these, which is all that it changes, is not used",
    file: "plugins/includes/plugin.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /\.exec\(.*\?\? \[\]/,
  },
  {
    why: "the first of these, which is all that it changes, is not used",
    file: "plugins/maths/svg.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /\.exec\(.*\?\? \[\]/,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/charts/vega.ts",
    change: /^EqualityOperator: .* >=? MOST_\w+ -> /,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/includes/plugin.ts",
    change: /> MOST_SIZE -> /,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/maths/plugin.ts",
    change: /^EqualityOperator: (wide|tall|drawn\.\w+) [<>] /,
  },
  {
    why: "Vega's own messages are always written like this",
    file: "plugins/charts/vega.ts",
    change: /^Regex: |^OptionalChaining: why/,
    line: /failed \(|Infinite extent|why\?\./,
  },
  {
    why: "Vega-Lite puts these at the start of a name",
    file: "plugins/charts/vega.ts",
    change: /^Regex: /,
    line: /OF_BOX = /,
  },
  {
    why: "the top of a chart is about 0",
    file: "plugins/charts/vega.ts",
    change: /bounds\.y2 \+ bounds\.y1$/,
  },
  {
    why: "Vega does not use what these give",
    file: "plugins/charts/vega.ts",
    change: /\(\) => logger -> /,
  },
  {
    why: "Vega draws nothing by itself for a name that it does not know either",
    file: "plugins/charts/vega.ts",
    change: /"none" -> ""$/,
  },
  {
    why: "it only lets go of memory",
    file: "plugins/charts/vega.ts",
    change: /view\.finalize\(\)/,
  },
  {
    why: "only code has a language",
    file: "plugins/contents/plugin.ts",
    change: /node\.type === "code" -> true$/,
  },
  {
    why: "only code has a language",
    file: "plugins/includes/plugin.ts",
    change: /node\.type === "code" -> true$/,
  },
  {
    why: "a document with a mistake in it is left as it was",
    file: "plugins/contents/plugin.ts",
    change: /\[node\] -> \[\]$/,
    line: /^ {6}return \[node\];/,
  },
  {
    why: "the end comes after the start, so it is never on the first line",
    file: "plugins/includes/plugin.ts",
    change: /end <= 0$/,
  },
  {
    why: "it finds the same at the start of each line, even if that is nothing",
    file: "plugins/includes/plugin.ts",
    change: /^Regex: /,
    line: /\.exec\(line\)/,
  },
  {
    why: "there is nothing after the last character that could be the same",
    file: "plugins/includes/plugin.ts",
    change: /length <= a\.length$/,
  },
  {
    why: "the names of languages are the same in capitals",
    file: "plugins/includes/plugin.ts",
    change: /toUpperCase\(\)/,
    line: /posix\.extname/,
  },
  {
    why: "md-export asks again once it has read the file, and only that answer counts",
    file: "plugins/includes/plugin.ts",
    change: /^ConditionalExpression: typeof text|^ArrayDeclaration: \[\] -> /,
    line: /typeof text !== "string"|root \? /,
  },
  {
    why: "messages name the line and not the column",
    file: "plugins/includes/plugin.ts",
    change: /start\.column/,
  },
  {
    why: "MathJax has nothing by these names to load",
    file: "plugins/maths/plugin.ts",
    change: /^BooleanLiteral: false -> true$|^ArrayDeclaration: \[\] -> /,
    line: /"all-packages"|autoload: /,
  },
  {
    why: "the pictures of MathJax always have these",
    file: "plugins/maths/plugin.ts",
    change: /^StringLiteral: |^OptionalChaining/,
    line: /needed\(/,
  },
  {
    why: "MathJax starts each formula at 0 on the left",
    file: "plugins/maths/plugin.ts",
    change: /left \* scale -> |page\.right \+ page\.left$/,
  },
  {
    why: "with a mistake in the config, nothing else counts",
    file: "plugins/maths/plugin.ts",
    change: /^ArrayDeclaration: \[\] -> |!errors\.length -> true$/,
    line: /errors\.length/,
  },
  {
    why: "text between the parts of a picture is not drawn",
    file: "plugins/maths/plugin.ts",
    change: /^StringLiteral: "" -> /,
    line: /\.join\(""\)/,
  },
  {
    why: "MathJax always writes a style in the same way",
    file: "plugins/maths/svg.ts",
    change: /^Regex: /,
    line: /stroke-width:/,
  },
  {
    why: "MathJax has no other attributes with names like these",
    file: "plugins/maths/svg.ts",
    change: /^Regex: /,
    line: /data-\|class\$/,
  },
  {
    why: "it then sets what is there already",
    file: "plugins/maths/svg.ts",
    change: /colour !== value -> true$/,
  },
  {
    why: "it is for a mistake of our own, or of the library, that no document leads to",
    file: "plugins/maths/svg.ts",
    change: /value === undefined -> false$|!next -> false$|^StringLiteral: "viewBox" -> ""$/,
  },
  {
    why: "only the arrows of a frame are turned, and they stay inside it",
    file: "plugins/maths/svg.ts",
    change: /^ArithmeticOperator: ([ab] \* [gik]|[cd] \* [hjl]|b \* g -> )/,
    line: /^ {2}[ab] \* [gik] \+ [cd] \* [hjl]/,
  },
  {
    why: "there is 0 here in the matrices of MathJax",
    file: "plugins/maths/svg.ts",
    change: /b && NaN$/,
  },
  {
    why: "Mermaid has no colour with the number 0",
    file: "plugins/mermaid/host.ts",
    change: /^StringLiteral: "" -> /,
    line: /numbered\(/,
  },
  {
    why: "Mermaid only needs some name here, or none",
    file: "plugins/mermaid/host.ts",
    change: /"(md-export|m)" -> ""$/,
  },
  {
    why: "there is no page that Mermaid could look for diagrams on",
    file: "plugins/mermaid/host.ts",
    change: /^BooleanLiteral: false -> true$/,
    line: /startOnLoad/,
  },
  {
    why: "a flowchart without settings has no other warning",
    file: "plugins/mermaid/host.ts",
    change: /"THEME_UNAVAILABLE" -> true$/,
  },
  {
    why: "Mermaid takes no notice of a theme that is not text",
    file: "plugins/mermaid/host.ts",
    change: /section\.theme === "string"/,
    line: /^ {4}if \(/,
  },
  {
    why: "without the colours of a design, it only does the same again",
    file: "plugins/mermaid/host.ts",
    change: /ofDesign -> true$/,
  },
  {
    why: "no mistake that Mermaid finds has anything but a number there",
    file: "plugins/mermaid/host.ts",
    change: /error\.line === "number"/,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/mermaid/plugin.ts",
    change: /< LONGEST_MESSAGE$/,
  },
  {
    why: "md-export writes the label itself",
    file: "plugins/numbering/plugin.ts",
    change: /^StringLiteral: "" -> /,
    line: /value = ""|join\(""\)/,
  },
  {
    why: "md-export leaves alone what does not lead to a caption",
    file: "plugins/numbering/plugin.ts",
    change: /^Regex: /,
    line: /test\(node\.url\)/,
  },
  {
    why: "no link leads to a name like this",
    file: "plugins/numbering/plugin.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /names \?\? \[\]|node\.data\.id\]/,
  },
  {
    why: "only a heading has an ID",
    file: "plugins/numbering/plugin.ts",
    change:
      /^(LogicalOperator|ConditionalExpression|OptionalChaining): node\.(type === "heading"|data\?\.id)/,
  },
  {
    why: "only code has a language",
    file: "plugins/numbering/plugin.ts",
    change: /node\.type === "code" -> true$/,
  },
  {
    why: "a document with a mistake in it is left as it was",
    file: "plugins/numbering/plugin.ts",
    change: /\[node\] -> \[\]$/,
    line: /^ {8}return \[node\];/,
  },
  {
    why: "it then looks at something that is no note, which changes nothing",
    file: "plugins/numbering/plugin.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /"footnoteDefinition" \? |captions\.get|#captions: /,
  },
  {
    why: "there is always a note, as Markdown has no reference to one that is not there",
    file: "plugins/numbering/plugin.ts",
    change: /^ConditionalExpression: note -> true$/,
  },
  {
    why: "md-export leaves out the children of what can have none",
    file: "plugins/numbering/plugin.ts",
    change: /^ConditionalExpression: !\("children" in node\) -> false$/,
  },
  always("numbering/plugin.ts", /names = \[\.\.\./, /^OptionalChaining/),
  {
    why: "what it stands for is then no size either",
    file: "plugins/qr/plugin.ts",
    change: /^StringLiteral: "" -> |^ArrayDeclaration: \[\] -> /,
    line: /unit = ""/,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/qr/plugin.ts",
    change: /< 0\.04045$|> CONTRAST$|<= SMALLEST_SQUARE$/,
  },
  always("qr/plugin.ts", /pictures\?\.main/, /^OptionalChaining/),
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/shared/settings.ts",
    change: /-> text\.length <= 1_000_000$/,
  },
  {
    why: "it only saves time with a large file",
    file: "plugins/shared/settings.ts",
    change: /1_000_000 -> true$/,
  },
  {
    why: "nothing reads the message of this, only its place",
    file: "plugins/shared/settings.ts",
    change: /^BooleanLiteral: false -> true$/,
    line: /lineCounter: lines/,
  },
  always("shared/messages.ts", /position\?\.start/, /^OptionalChaining/),
  {
    why: "an empty part changes nothing",
    file: "plugins/shared/messages.ts",
    change: /from < chunk\.length -> (true|from <= chunk\.length)$/,
  },
  {
    why: "the characters are the same with or without it",
    file: "plugins/shared/characters.ts",
    change: /^StringLiteral: "u" -> ""$/,
  },
  {
    why: "who leaves it out only asks if anything changes",
    file: "plugins/shared/characters.ts",
    change: /^StringLiteral: "" -> /,
  },
  {
    why: "there is nothing after the last character, and a blank line at the end is left out",
    file: "plugins/tables/plugin.ts",
    change: /at <= text\.length$/,
    line: /^ +while/,
  },
  always("tables/plugin.ts", /only !== undefined/, /-> true$/),
  {
    why: "what it stands for is then no column either",
    file: "plugins/tables/plugin.ts",
    change: /^ArrayDeclaration: \[\] -> /,
    line: /Object\.entries\(column\)/,
  },
  {
    why: "without a name there is no heading either",
    file: "plugins/tables/plugin.ts",
    change: /typeof name !== "string" -> false$/,
  },
  {
    why: "md-export asks again once it has read the file, and only that answer counts",
    file: "plugins/tables/plugin.ts",
    change: /typeof text === "string" -> true$/,
  },
  always("maths/svg.ts", /preserveAspectRatio"\) \?\? ""|get\(name\) \?\? "0"/, /^StringLiteral/),
  {
    why: "MathJax has no other value with that in it",
    file: "plugins/maths/svg.ts",
    change: /^Regex: /,
    line: /x\(Min\|Mid\|Max\)/,
  },
  {
    why: "nobody could tell a limit that is one more or less",
    file: "plugins/maths/svg.ts",
    change: />= MOST_LEVELS$/,
  },
  {
    why: "a line of a formula is as tall as its frame",
    file: "plugins/maths/svg.ts",
    change: /frame\[0\] \* width$|\* scale\) \* 2$/,
  },
  {
    why: "the ends of a sign that is made longer go further out than its middle",
    file: "plugins/maths/svg.ts",
    change: /^StringLiteral: "(x|width|height)" -> ""$/,
    line: /\} else points = corners/,
  },
  {
    why: "it only saves time",
    file: "plugins/maths/svg.ts",
    change: /^ConditionalExpression: half -> true$/,
  },
  {
    why: "it is for a mistake of our own, or of the library, that no document leads to",
    file: "plugins/maths/svg.ts",
    change: /"aZz"|"MLCl"\.includes\(command\) -> true$/,
  },
  always("charts/plugin.ts", /position\?\.start/, /^OptionalChaining/),
  always("includes/plugin.ts", /position\?\.start/, /^OptionalChaining/),
  always("maths/svg.ts", /list\.match/),
  {
    why: "only who looks for a fault of the plugin sees it",
    file: "plugins/charts/plugin.ts",
    change: /`chart on line /,
  },
  {
    why: "each path of MathJax starts with a place of its own",
    file: "plugins/maths/svg.ts",
    change: /^ArrayDeclaration: \[0, 0\] -> /,
  },
  {
    why: "MathJax writes no number without one before its dot",
    file: "plugins/maths/svg.ts",
    change: /^Regex: /,
    line: /list\.match/,
  },
];
