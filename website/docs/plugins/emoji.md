---
search_title: Emoji shortcodes in Markdown documents
description: "Turn GitHub's emoji shortcodes, such as :tada:, into emoji in a PDF, Word file, web page or image."
---

# Emoji

Turns names such as `:tada:` into emoji, as GitHub does. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  emoji:
    enabled: true
```

```md title="notes.md"
# Version 2 is out :tada:

All tests pass :white_check_mark: Thank you :+1:
```

- **The names are GitHub's**, all of [this list](https://github.com/ikatyang/emoji-cheat-sheet). A name that is not in it stays as it is.
- **GitHub's own pictures**, such as `:octocat:`, are no emoji, and stay as text.
- **Code, addresses, the descriptions of pictures, and tables from CSV files** do not change. Neither do titles in a config or front matter, where you can write the emoji itself.
- **Links to a heading** use its name, as on GitHub: `[News](#version-2-is-out-tada)`. In a [combined document](../jobs.md#combined-documents) they work as well, but the heading's own address there has no `tada`.
- **Emoji themselves**, such as 🎉, need no plugin.
