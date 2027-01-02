A picture alone:

```tree
[{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}]}]}]
```

A picture and text:

```tree
[{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}, {"type": "text", "value": " and text"}]}]}]
```

Two pictures:

```tree
[{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}, {"type": "image", "url": "icon.svg", "alt": "An icon", "title": null}]}]}]
```

Plain:

```tree
[{"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "One"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Two"}]}]}]
```

With a title:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {"title": "A title"}, "data": {"look": {"accent": "#8250df"}}}]
```

Without a look:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {"title": "A title"}}]
```

Without one:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Text"}]}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}]
```

A title and no more:

```tree
[{"type": "containerDirective", "children": [], "name": "box", "attributes": {"title": "Only a title"}, "data": {"look": {"accent": "#8250df"}}}]
```

In each other:

```tree
[{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Deepest"}]}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}]
```

Columns:

```tree
[{"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "One"}]}], "name": "box", "attributes": {"title": "A title"}, "data": {"look": {"accent": "#8250df"}}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Two"}]}], "name": "box", "attributes": {}, "data": {"look": {"accent": "#8250df"}}}, {"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Three"}]}]}, {"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Four"}]}], "name": "box", "attributes": {}}], "name": "box", "attributes": {"title": "Around one"}, "data": {"look": {}}}, {"type": "paragraph", "children": [{"type": "text", "value": "Five"}]}], "name": "box", "attributes": {}, "data": {"columns": [2, 1, 1]}}]
```

Many columns:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "0"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "1"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "2"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "3"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "4"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "5"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "6"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "7"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "8"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "9"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "10"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "11"}]}], "name": "box", "attributes": {}, "data": {"columns": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]}}]
```

Titles on columns and groups:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "a"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "b"}]}], "name": "box", "attributes": {"title": "On columns"}, "data": {"columns": [1, 1]}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "c"}]}], "name": "box", "attributes": {"title": "On a group"}, "data": {"group": true}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "d"}]}], "name": "box", "attributes": {}, "data": {"look": {"accent": {"light": "quiet", "dark": "#ffffff"}, "fill": {"light": "line", "dark": "#000000"}}}}, {"type": "paragraph", "children": [{"type": "text", "value": "In two colours", "data": {"look": {"colour": {"light": "link", "dark": "#ffffff"}}}}]}]
```
