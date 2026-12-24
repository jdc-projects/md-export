# The hours are UTC, wherever this runs

```mermaid
gantt
  dateFormat YYYY-MM-DDTHH:mm
  axisFormat %d %H:%M
  section Night
    Starts at 01.30 :a, 2026-01-31T01:30, 3h
    Ends at 13.30 :b, after a, 9h
```

```mermaid
gantt
  dateFormat YYYY-MM-DD
  axisFormat %Y-%m-%d
  excludes weekends
  section Across a clock change
    From Friday 27 March :a, 2026-03-27, 5d
    One week later :b, after a, 1w
```

```mermaid
gantt
  dateFormat YYYY-MM-DD
  axisFormat %d %b %H:%M
  section Dates in another form
    From 29 March :a, 29-Mar-2026, 12h
```
