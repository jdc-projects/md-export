---
title: Harbour Ferry Review
subtitle: The first year of the new crossing
author: Planning team
date: 2026-03-02
---

# Harbour Ferry Review

A look at the first year of the new crossing, and what we suggest for the second. Passenger numbers grew in **every quarter**, and most delays had one cause.[^1]

## What we found

The ferry carried 412,000 people, a fifth more than planned. Weekend trips grew fastest, as [the survey](https://example.com) predicted.

| Quarter | Passengers | On time |
| ------- | ---------: | ------: |
| Spring  |     84,000 |     91% |
| Summer  |    139,000 |     87% |
| Autumn  |    102,000 |     94% |
| Winter  |     87,000 |     96% |

> [!NOTE]
> Summer counts include the festival week, when we ran two boats.

### How a trip is planned

```mermaid
flowchart LR
  book[Booking] --> check{Room left?}
  check -- yes --> board[Board]
  check -- no --> next[Next boat]
```

## What we suggest

1. Run two boats from June to August.
2. Open the ticket office at seven.
3. Publish live times:

```python
def next_boat(now, times):
    return min(t for t in times if t > now)
```

> The best crossing is the one nobody has to think about.

[^1]: Low tide at the north pier.

> [!WARNING]
> The pier closes in a storm.
