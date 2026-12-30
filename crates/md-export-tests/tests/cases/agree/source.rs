//! Finds the words of a document that its readers should see.

/// What has no words for readers, by how it starts and ends, or is left out with a warning that does not repeat it.
const PARTS: [(&str, &str); 6] = [
    ("<!--", "-->"),
    ("<script", "</script>"),
    ("<style", "</style>"),
    ("](", ")"),
    ("[^", "]"),
    ("[!", "]"),
];

/// Those of three letters or more, without what Markdown has for programs: front matter, names of notes,
/// and code with a language, which can be for a plugin. Nor those in a part whose first line has a warning.
pub(super) fn words(source: &str, warnings: &str) -> Vec<String> {
    let mut text = without_code(&source.replace("\r\n", "\n"));
    if let Some((settings, body)) = text.split_once("\n---\n")
        && settings.starts_with("---\n")
    {
        text = "\n".repeat(settings.matches('\n').count() + 2) + body;
    }
    for (start, end) in PARTS {
        text = without(&text, start, end);
    }
    // Tags and signs with a name, such as `&lt;`.
    let is_tag = |inside: &str| inside.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
    text = without_if(&text, ("<", ">"), |inside| {
        is_tag(inside) && !inside.contains("\n\n")
    });
    text = without_if(&text, ("&", ";"), |inside| {
        inside.chars().all(char::is_alphanumeric)
    });
    let mut found = vec![];
    let mut has_warning = false;
    for (index, line) in text.lines().enumerate() {
        let is_named = warnings.contains(&format!(": line {}: ", index + 1));
        has_warning = is_named || has_warning && !line.trim().is_empty();
        // Nor the addresses of links that are elsewhere. Notes have lost their names above.
        if !(has_warning || line.starts_with('[') && line.contains("]:")) {
            let words = line.split(|character: char| !character.is_alphabetic());
            found.extend(
                words
                    .filter(|word| word.chars().count() > 2)
                    .map(Into::into),
            );
        }
    }
    found
}

/// Each line is still there, but empty where it is in code with a language.
fn without_code(text: &str) -> String {
    let mut found = String::new();
    let mut open: Option<(&str, bool)> = None; // what closes it, and whether its text shows
    for line in text.lines() {
        let start = line.trim_start_matches([' ', '>', '-', '*', '\t']);
        let marks = start.len() - start.trim_start_matches(['`', '~']).len();
        let (mark, rest) = start.split_at(marks);
        let mut is_shown = open.is_none_or(|(_, is_shown)| is_shown);
        match open {
            Some((end, _)) if start.starts_with(end) => open = None,
            None if marks > 2 && !rest.contains('`') => {
                is_shown = rest.is_empty();
                open = Some((mark, is_shown));
            }
            _ => {}
        }
        found += if is_shown { line } else { "" };
        found.push('\n');
    }
    found
}

/// Leaves out what is between the two, but not its line breaks.
fn without(text: &str, start: &str, end: &str) -> String {
    without_if(text, (start, end), |_| true)
}

fn without_if(text: &str, (start, end): (&str, &str), is_out: impl Fn(&str) -> bool) -> String {
    let mut parts = text.split(start);
    let mut found = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let whole = part.split_once(end).filter(|(inside, _)| is_out(inside));
        let (inside, rest) = whole.unwrap_or(("", part));
        found.extend(std::iter::repeat_n('\n', inside.matches('\n').count()));
        found = found + " " + rest;
    }
    found
}
