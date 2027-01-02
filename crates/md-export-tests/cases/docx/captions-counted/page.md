# Title

Right:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

One is missing:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

One is there twice:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

In another order:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

One is no caption:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "title"}], "url": "#title"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#title", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

The first is none:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "title"}], "url": "#title"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#title", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

One of another kind:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "t1"}], "url": "#t1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#t1", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

Ordered:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}, "ordered": true, "start": 1}]
```

A place in it:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2", "data": {"names": ["spot"]}}], "url": "#f2"}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}]}]}], "data": {"marker": "", "role": "captions"}}]
```

The other kind:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "t1"}], "url": "#t1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#t1", "data": {"page": true}}]}]}], "data": {"marker": "", "role": "captions"}}]
```

No role:

```tree
[{"type": "list", "children": [{"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f1"}], "url": "#f1"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f1", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f2"}], "url": "#f2"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f2", "data": {"page": true}}]}]}, {"type": "listItem", "children": [{"type": "paragraph", "children": [{"type": "link", "children": [{"type": "text", "value": "f3"}], "url": "#f3"}, {"type": "text", "value": "", "data": {"filler": true}}, {"type": "link", "children": [], "url": "#f3", "data": {"page": true}}]}]}], "data": {"marker": "", "role": null}}]
```

None:

```tree
[{"type": "list", "children": [], "data": {"marker": "", "role": "captions"}}]
```

Captions:

```tree
[{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "What it is of"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Figure ", "data": {"count": {"of": "figure"}}}, {"type": "text", "value": ": f1"}], "data": {"caption": true}}], "name": "figure", "attributes": {}, "data": {"names": ["f1"]}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "What it is of"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Figure ", "data": {"count": {"of": "figure"}}}, {"type": "text", "value": ": f2"}], "data": {"caption": true}}], "name": "figure", "attributes": {}, "data": {"names": ["f2"]}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "What it is of"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Figure ", "data": {"count": {"of": "figure"}}}, {"type": "text", "value": ": f3"}], "data": {"caption": true}}], "name": "figure", "attributes": {}, "data": {"names": ["f3"]}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "What it is of"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Table ", "data": {"count": {"of": "table"}}}, {"type": "text", "value": ": t1"}], "data": {"caption": true}}], "name": "figure", "attributes": {}, "data": {"names": ["t1"]}}]
```

What has a number:

```tree
[{"type": "heading", "children": [{"type": "text", "value": "Heading "}, {"type": "text", "value": "Part ", "data": {"count": {"of": "part"}}}], "depth": 3, "data": {"names": ["inheading"]}}, {"type": "blockquote", "children": [{"type": "heading", "children": [{"type": "text", "value": "Part ", "data": {"count": {"of": "part"}}}], "depth": 4}], "data": {"names": ["around-heading"]}}, {"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Part ", "data": {"count": {"of": "part"}}}], "data": {"names": ["paragraph"]}}], "data": {"names": ["around-paragraph"]}}, {"type": "blockquote", "children": [{"type": "paragraph", "children": [{"type": "strong", "children": [{"type": "text", "value": "Part ", "data": {"count": {"of": "part"}}}], "data": {"names": ["strong"]}}]}]}, {"type": "table", "children": [{"type": "tableRow", "children": [{"type": "tableCell", "children": [{"type": "text", "value": "Part ", "data": {"count": {"of": "part"}}}], "data": {"names": ["cell"]}}]}], "align": [null], "data": {"names": ["around-cell"]}}, {"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "Two"}], "data": {"names": ["inside"]}}, {"type": "paragraph", "children": [{"type": "text", "value": "Plate ", "data": {"count": {"of": "plate"}}}, {"type": "text", "value": "Plate ", "data": {"count": {"of": "plate"}, "names": ["second"]}}], "data": {"caption": true, "names": ["caption"]}}], "name": "figure", "attributes": {}, "data": {"names": ["two"]}}, {"type": "containerDirective", "children": [{"type": "containerDirective", "children": [{"type": "paragraph", "children": [{"type": "text", "value": "What it is of"}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Plate ", "data": {"count": {"of": "plate"}}}, {"type": "text", "value": ": inner"}], "data": {"caption": true}}], "name": "figure", "attributes": {}, "data": {"names": ["inner"]}}, {"type": "paragraph", "children": [{"type": "text", "value": "After it"}]}], "name": "box", "attributes": {}, "data": {"names": ["around-figure"]}}]
```

Links:

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "f2 is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#f2"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "inheading is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#inheading"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "around-heading is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#around-heading"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "paragraph is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#paragraph"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "around-paragraph is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#around-paragraph"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "strong is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#strong"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "cell is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#cell"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "around-cell is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#around-cell"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "two is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#two"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "inside is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#inside"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "caption is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#caption"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "second is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#second"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "inner is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#inner"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "around-figure is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#around-figure"}, {"type": "text", "value": "."}]}, {"type": "paragraph", "children": [{"type": "text", "value": "spot is "}, {"type": "link", "children": [{"type": "text", "value": "x", "data": {"label": true}}], "url": "#spot"}, {"type": "text", "value": "."}]}]
```

## Chapter 1

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}]
```

## Chapter 2

```tree
[{"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}, {"type": "paragraph", "children": [{"type": "text", "value": "Step ", "data": {"count": {"of": "step", "byChapter": true}}}]}]
```
