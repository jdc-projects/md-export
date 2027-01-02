A lead in a box is none:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "One"}], "depth": 1}, {"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "In a box"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "And on"}]}, {"type": "code", "children": [], "value": "x", "lang": null}]}, {"type": "paragraph", "children": [{"type": "text", "value": "After the box"}]}]
```

A list is no lead:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "Two"}], "depth": 1}, {"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Item"}]}]}], "ordered": false}, {"type": "paragraph", "children": [{"type": "text", "value": "After the list"}]}]
```

Nor is a subtitle:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "Three"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "text", "value": "Its subtitle"}], "data": {"role": "subtitle"}}, {"type": "paragraph", "children": [{"type": "text", "value": "The lead"}, {"type": "strong", "children": [{"type": "text", "value": " in bold"}]}]}, {"type": "paragraph", "children": [{"type": "text", "value": "More"}]}]
```

A heading in a box has none:

```tree
[{"type": "blockquote", "children": [{"type": "heading", "children": [{"type": "text", "value": "In a box"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}]}, {"type": "paragraph", "children": [{"type": "text", "value": "After it"}]}]
```

A caption is no lead:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "Four"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "text", "value": "It is called so"}], "data": {"caption": true}}, {"type": "paragraph", "children": [{"type": "text", "value": "No lead"}]}]
```

A subtitle in a box:

```tree
[{"type": "containerDirective", "children": [{"type": "heading", "children": [{"type": "text", "value": "Five"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "text", "value": "Plain "}, {"type": "strong", "children": [{"type": "text", "value": "bold"}]}, {"type": "emphasis", "children": [{"type": "text", "value": " italic"}, {"type": "strong", "children": [{"type": "text", "value": " both"}]}]}], "data": {"role": "subtitle"}}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}}]
```

With colours:

```tree
[{"type": "containerDirective", "children": [{"type": "heading", "children": [{"type": "text", "value": "Six"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "strong", "children": [{"type": "text", "value": "Coloured", "data": {"look": {"colour": "#123456"}}}]}, {"type": "text", "value": " and not"}], "data": {"role": "subtitle"}}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}}]
```

With code:

```tree
[{"type": "containerDirective", "children": [{"type": "heading", "children": [{"type": "text", "value": "Seven"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "strong", "children": [{"type": "inlineCode", "value": "code"}, {"type": "text", "value": " in bold"}]}], "data": {"role": "subtitle"}}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}}]
```

Code alone:

```tree
[{"type": "containerDirective", "children": [{"type": "heading", "children": [{"type": "text", "value": "Eight"}], "depth": 1}, {"type": "paragraph", "children": [{"type": "inlineCode", "value": "code"}, {"type": "text", "value": " and text"}], "data": {"role": "subtitle"}}], "name": "box", "attributes": {}}]
```

A table above a subtitle:

```tree
[{"type": "containerDirective", "children": [{"type": "table", "children": [{"type": "tableRow", "children": [{"type": "tableCell", "children": [{"type": "text", "value": "A"}]}]}, {"type": "tableRow", "children": [{"type": "tableCell", "children": [{"type": "text", "value": "B"}]}]}], "align": [null]}, {"type": "paragraph", "children": [{"type": "text", "value": "Below it"}], "data": {"role": "subtitle"}}], "name": "box", "attributes": {}}]
```

A formula:

```tree
[{"type": "math", "value": "a+b"}, {"type": "list", "children": [{"type": "listItem", "children": [{"type": "math", "value": "c"}]}], "ordered": false}]
```

A box without anything:

```tree
[{"type": "containerDirective", "name": "box", "attributes": {}, "children": [{"type": "paragraph", "children": [{"type": "text", "value": "In it"}]}]}]
```

Contents in a box:

```tree
[{"type": "blockquote", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "Last"}], "url": "#last"}]}]}], "data": {"marker": "", "role": "contents"}}]}]
```

Headings at marks:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "blockquote", "children": [{"type": "heading", "children": [{"type": "text", "value": "In a quote"}], "depth": 3}]}]}], "ordered": true, "start": 1}]
```

# Last

A note.[^t] Another.[^l] An empty one.[^e]

[^t]: | In | a note |
    | -- | -- |
    | 1 | 2 |

[^l]: - A list

    And text

[^e]:

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "End"}]}, {"type": "code", "children": [], "value": "last", "lang": null, "data": {"endNames": ["very-end"]}}, {"type": "containerDirective", "children": [], "name": "box", "attributes": {}, "data": {"names": ["empty"]}}]
```
