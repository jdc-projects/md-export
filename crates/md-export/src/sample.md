---
title: A sample of everything
author: [Ada Lovelace, Grace Hopper]
date: 2026-01-31
---

# A sample of everything

The first paragraph after the title, which some designs make larger. This page has something of all that a design can change.

```contents

```

## Text

Text can be **bold**, _italic_, ~~struck out~~ or `code`, and have [links](https://example.com) and notes.[^1] Each paragraph is long
enough to have more than one line, so that the space between the lines can be seen, and so can the place where they end.

1. A list with numbers
2. And another entry
   - With one inside it

- [x] A task that is done
- [ ] One that is not

> A quote, which is somebody else's words.

[^1]: At the foot of the page, or at the end.

### A heading of level 3

Some text.

#### One of level 4

Some more.

##### One of level 5

###### One of level 6

The last of these.

## A table

| Quarter | Visitors | On time |
| ------- | -------: | ------: |
| Spring  |   84,000 |     91% |
| Summer  |  139,000 |     87% |
| Autumn  |  102,000 |     94% |
| Winter  |   87,000 |     96% |

## Boxes

> [!NOTE]
> Something to know.

> [!TIP]
> Something that helps.

> [!WARNING]
> Something to be careful with.

## Code and formulas

```python
def next_boat(now, times):
    """The first boat that has not left."""
    return min(time for time in times if time > now)
```

$$
\bar{x} = \frac{1}{n} \sum_{i=1}^{n} x_i
$$

## A diagram

```mermaid
flowchart LR
  A[Booking] --> B{Room left?}
  B -->|yes| C[Board]
  B -->|no| D[Next boat]
```

## A chart

```vega-lite
{
  "description": "Visitors by quarter, on two piers",
  "width": 300,
  "height": 160,
  "data": { "values": [
    { "quarter": "Spring", "pier": "North", "visitors": 50 }, { "quarter": "Spring", "pier": "South", "visitors": 34 },
    { "quarter": "Summer", "pier": "North", "visitors": 81 }, { "quarter": "Summer", "pier": "South", "visitors": 58 },
    { "quarter": "Autumn", "pier": "North", "visitors": 60 }, { "quarter": "Autumn", "pier": "South", "visitors": 42 }
  ] },
  "mark": "bar",
  "encoding": {
    "x": { "field": "quarter", "sort": null, "axis": { "labelAngle": 0 } },
    "y": { "field": "visitors", "type": "quantitative" },
    "xOffset": { "field": "pier" },
    "color": { "field": "pier" }
  }
}
```
