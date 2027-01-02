Tips:

```tree
[{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "At most"}], "url": "https://a.example", "title": "tttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt"}, {"type": "link", "children": [{"type": "text", "value": "too long"}], "url": "https://b.example", "title": "ttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt"}, {"type": "link", "children": [{"type": "text", "value": "none"}], "url": "https://c.example", "title": ""}, {"type": "link", "children": [{"type": "text", "value": "spaces"}], "url": "  a page.md\n", "title": null}]}]
```

Links in links:

```tree
[{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "a "}, {"type": "strong", "children": [{"type": "link", "children": [{"type": "text", "value": "inner"}], "url": "https://b.example", "title": null}]}, {"type": "text", "value": " b"}], "url": "https://a.example", "title": null}]}]
```

Keys:

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "a", "data": {"style": ["kbd"]}}, {"type": "text", "value": "b", "data": {"style": ["kbd"]}}, {"type": "text", "value": "c"}, {"type": "strong", "children": [{"type": "text", "value": "d"}, {"type": "text", "value": "e", "data": {"style": ["kbd"]}}]}, {"type": "emphasis", "children": [{"type": "text", "value": "f", "data": {"style": ["kbd"]}}, {"type": "text", "value": "g"}]}, {"type": "text", "value": "h", "data": {"style": ["kbd"]}}]}]
```

Levels:

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "a", "data": {"style": ["sup"]}}, {"type": "text", "value": "b", "data": {"style": ["sub"]}}, {"type": "text", "value": "c", "data": {"style": ["sup", "sup"]}}, {"type": "text", "value": "d", "data": {"style": ["sup", "sub", "mark"]}}, {"type": "text", "value": "e", "data": {"style": ["mark", "sup"]}}, {"type": "text", "value": "f", "data": {"style": ["kbd", "sup"]}}, {"type": "inlineCode", "value": "g", "data": {"style": ["sub"]}}]}]
```

Badges:

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "left to right", "data": {"look": {"fill": "#eeeeee"}}}, {"type": "text", "value": "שלום to right", "data": {"look": {"fill": "#eeeeee"}}}, {"type": "text", "value": "to שלום", "data": {"look": {"fill": "#eeeeee"}}}, {"type": "text", "value": "", "data": {"look": {"fill": "#eeeeee"}}}, {"type": "text", "value": "large", "data": {"look": {"size": 2, "colour": "link"}}}]}]
```

Pages:

```tree
[{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "its "}, {"type": "strong", "children": [{"type": "text", "value": "text"}]}, {"type": "break"}, {"type": "text", "value": " here"}], "url": "#a-note", "data": {"page": true}}]}]
```

Pictures:

```tree
[{"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": "A <title>"}]}, {"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "", "title": null}]}, {"type": "paragraph", "children": [{"type": "text", "value": "In "}, {"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}, {"type": "text", "value": " text"}]}, {"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null, "data": {"width": {"percent": 50}}}]}, {"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null, "data": {"width": 20, "height": 90}}]}, {"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null, "data": {"height": 5000}}]}, {"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null, "data": {"width": 1}}], "data": {"align": "right"}}]
```

Places:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "A note"}], "depth": 2}, {"type": "paragraph", "children": [{"type": "text", "value": "One", "data": {"names": ["one", "uno"]}}, {"type": "strong", "children": [{"type": "text", "value": "Two", "data": {"names": ["two"]}}]}]}, {"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "1"}], "url": "#one"}, {"type": "link", "children": [{"type": "text", "value": "1"}], "url": "#uno"}, {"type": "link", "children": [{"type": "text", "value": "2"}], "url": "#two"}]}]
```

Code:

```tree
[{"type": "code", "children": [], "value": "a\n\n  b", "lang": null}, {"type": "blockquote", "children": [{"type": "code", "children": [], "value": "in a box", "lang": null}]}, {"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "x"}]}, {"type": "code", "children": [], "value": "narrow", "lang": null}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}]}], "ordered": false}, {"type": "code", "children": [], "value": "one", "lang": null}, {"type": "code", "children": [], "value": "two", "lang": null}]
```
