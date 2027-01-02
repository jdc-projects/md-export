Code and quotes:

```tree
[{"type": "containerDirective", "children": [{"type": "code", "children": [], "value": "code", "lang": null}, {"type": "paragraph", "children": [{"type": "text", "value": "Wide"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 30]}}, {"type": "containerDirective", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Quote"}]}]}]}], "ordered": false}, {"type": "paragraph", "children": [{"type": "text", "value": "Wide"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 30]}}, {"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Quote"}]}]}], "name": "box", "attributes": {}}, {"type": "paragraph", "children": [{"type": "text", "value": "Wide"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 30]}}]
```

Boxes in boxes:

```tree
[{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Deepest"}]}], "name": "box", "attributes": {}}], "name": "box", "attributes": {}}], "name": "box", "attributes": {"title": "A title"}}, {"type": "paragraph", "children": [{"type": "text", "value": "Wide"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 6]}}]
```

Text after a list:

```tree
[{"type": "containerDirective", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Item"}]}]}], "ordered": false}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}}, {"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Item"}]}]}], "ordered": false}, {"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}}, {"type": "paragraph", "children": [{"type": "text", "value": "Wide"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 1]}}]
```

A quote with a wide formula:

```tree
[{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Text "}, {"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}, {"type": "text", "value": " and more"}]}]}]
```
