---
title: Everything
---

# The harbour, with a title that is long enough to need a second line

The first paragraph after the title, with a [link](https://example.com), `code` and **bold**, _italic_ and ~~deleted~~
text. It has a note.[^1]

The second paragraph is as the others are. It is long enough for two lines, so that the space between them shows, and where they end.

- [Contents](#lists)

## With a [link](#lists), `code`, <mark>a mark</mark> and <kbd>Ctrl</kbd>

## Level two, also long enough to go on to a second line of its own, if letters are large

### Level three

#### Level four

##### Level five

###### Level six

Text after it.

## Lists

1. One
2. Two, with more in it:
   - Inside
     - Deeper, with `code` and enough words that they do not all fit on the first line of the list
   - Again
3. Three

- [x] Done
- [ ] To do

## Tables

| Left, `code` | [Centre](#lists) | <kbd>Right</kbd> <mark>x</mark> |
| :------------- | :----: | ------: |
| One            |  a, b  |   1,000 |
| Two and `code` | [link](#lists) | 200 |
| Three          |   c    |      30 |

| A table with much more in each of its columns | Than would fit on one line of the page | So it goes on to more of them |
| --------------------------------------------- | -------------------------------------- | ----------------------------- |
| Words enough for a second line in this one    | And here too, for good measure         | The last                      |

## Boxes

> [!NOTE]
> A note, with a [link](#lists) and `code`.
>
> - And a list

> [!TIP]
> A tip.

> [!WARNING]
> A warning.
>
> ## A heading in it
>
> | A | B |
> | - | - |
> | 1 | 2 |

> [!CAUTION]
> Beware.
>
> > [!TIP]
> > In another.

<details open>
<summary>Details</summary>

What is in them.

</details>

## Quotes

> One line.

> A quote of two paragraphs, of which the first is long enough to go on to a second line of its own on paper.
>
> The second has `code` and a [link](#lists).

> A quote with a list:
>
> 1. One
>
> > And another quote

## Code and formulas

```python
def next_boat(now, times):
    # The first one that is later
    return min(time for time in times if time > now)
```

Inline $a^2 + b^2$, and <kbd>Ctrl</kbd>+<kbd>C</kbd>, <mark>marked</mark>, H<sub>2</sub>O.

$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

## Captions

| Route | Trips |
| ----- | ----: |
| North |   412 |

: A table with a caption that is long enough to go on to a second line of its own on narrow paper, and a [link](#lists)

```text
boat = next
```

: Code with a caption

---

The end.

[^1]: A note with `code` and a [link](#lists).

> A quote with a list:
>
> - One
> - Two
