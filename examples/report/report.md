---
title: The first year of the harbour ferry
subtitle: Who used it, how often it was on time, and what comes next
author: The planning team
date: 2026-03-16
---

# The first year of the harbour ferry

The new crossing opened in March 2025. This report looks at who used it, how often it was on time, and what we suggest for its second
year. In short: it carried **412,000 passengers**, a fifth more than planned, and most delays had one cause.[^tide]

```contents
depth: 2
```

## Who used it

Summer was the busiest season, as expected. Weekends grew faster than weekdays, and in August two in five passengers came on one.

```vega-lite
{
  "description": "Passengers in each month, on weekdays and at weekends. Both are highest in August",
  "data": { "url": "months.csv" },
  "width": 460,
  "height": 190,
  "mark": "bar",
  "encoding": {
    "x": { "field": "month", "type": "ordinal", "timeUnit": "yearmonth", "title": null, "axis": { "format": "%b", "labelAngle": 0 } },
    "y": { "field": "passengers", "type": "quantitative", "title": "Passengers" },
    "color": { "field": "days", "title": null }
  }
}
```

## How it did

```table
file: quarters.csv
columns:
  - quarter: Season
  - passengers: Passengers
  - on time: On time
  - income: Income
```

A crossing counts as on time if it leaves within five minutes of the timetable.[^count] The figures for summer include the week of the
festival, when two boats ran.

### What passengers said

We asked 1,150 passengers in October. Nine in ten would use the ferry again. What they asked for most was a later boat home:

> I would leave the car at home every day if the last boat were after eight.

## What it cost

The ferry earned £1,241,000 and cost £1,180,000 to run. Fuel was a third of the cost, so the price of fuel matters more than anything
else we looked at.

## What we suggest

1. **Run two boats from June to August.** One could not carry everybody on 23 days.
2. **Add a boat at 20:30** on weekdays, as a trial of one year.
3. **Dredge the north pier** before the summer, which would end most of the delays.

| Suggestion   | Cost in a year | When       |
| ------------ | -------------: | ---------- |
| Second boat  |       £140,000 | From June  |
| Evening boat |        £38,000 | From April |
| North pier   |        £65,000 | Once       |

<!-- landscape -->

## Every month

| Passengers |        Mar |        Apr |        May |        Jun |        Jul |        Aug |        Sep |        Oct |        Nov |        Dec |        Jan |        Feb |        Year |
| ---------- | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ---------: | ----------: |
| Weekdays   |     18,000 |     18,000 |     19,000 |     25,000 |     28,000 |     29,000 |     24,000 |     21,000 |     18,000 |     20,000 |     19,000 |     19,000 |     258,000 |
| Weekends   |      8,000 |     10,000 |     11,000 |     17,000 |     19,000 |     21,000 |     16,000 |     13,000 |     10,000 |     10,000 |      9,000 |     10,000 |     154,000 |
| **All**    | **26,000** | **28,000** | **30,000** | **42,000** | **47,000** | **50,000** | **40,000** | **34,000** | **28,000** | **30,000** | **28,000** | **29,000** | **412,000** |

<!-- portrait -->

[^tide]: At low tide, the boat has to wait outside the north pier. This caused 61% of all delays.

[^count]: We counted all 9,490 crossings. The 42 that were cancelled for storms are not in the figures.
