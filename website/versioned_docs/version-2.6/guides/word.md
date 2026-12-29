---
search_title: Markdown to Word that others can edit
description: Turn Markdown into a Word document with real headings, lists, tables and footnotes, that colleagues can edit and comment on.
---

# Markdown to Word that others can edit

You write in Markdown, and somebody else wants a Word file to change or comment on. With [md-export](../install.md) they get one that behaves as if it had been written in Word.

Save this as `proposal.md`:

```md title="proposal.md"
# Move the team to one calendar

We keep three calendars, and miss about two meetings a month because of it.[^count]

## What we propose

1. Everybody uses the shared calendar from 1 March.
2. We close the other two:
   - the one for rooms
   - the one for holidays
3. After a month, we ask whether it helped.

## What it costs

| Work             | Who   | Days |
| ---------------- | ----- | ---: |
| Move the entries | Priya |    2 |
| Show the team    | Tom   |    1 |

## Before we start

- [x] Ask the other teams
- [ ] Agree on a date

[^count]: Counted from November to January.
```

Then run:

```bash
md-export convert proposal.md --format docx
```

This writes `proposal.docx`. What is in it, here as a picture that md-export makes with `--format png`:

![Headings, a numbered list with bullets inside, a table, a list of tasks and a footnote](images/word.png)

## What your colleagues can do with it

- **Find their way:** the headings are Word's own, so they are in its navigation pane.
- **Restyle it:** change the style "Heading 1" once, and every such heading follows.
- **Add an item to a list or a footnote**, and the numbers after it follow.
- **Tick the tasks:** the boxes can be clicked.
- **Read long tables:** the header row is there again on each page.

What they change does not come back into your Markdown. So agree who changes what, or ask for comments, and make those changes in the Markdown.

## Your own look

A [design](../designs.md) sets the colours, fonts, tables and more, and can add a logo and a header:

```bash
md-export convert proposal.md --format docx --design formal
```

## More

- [Paper, margins, fonts, and what Word does its own way](../plugins/docx.md)
- [Fonts that every reader sees](../fonts.md#in-word)
- [A list of contents](../plugins/contents.md)
