---
title: How long does a cup of tea stay warm?
author: [Ada Marsh, Tom Reyes]
date: 2026-01-20
---

# How long does a cup of tea stay warm?

**Summary.** We measured how a cup of tea cools, and compared it with Newton's law of cooling. A lid keeps tea warm for almost twice as
long. A warmed cup makes hardly any difference.

## The model

Newton's law says that tea cools faster the warmer it is than the room. With $T$ for the temperature of the tea, $T_r$ for that of the
room, and $k$ for how fast the cup loses heat:

$$
\frac{dT}{dt} = -k\,(T - T_r)
$$

Tea that starts at $T_0$ therefore has, after the time $t$, the temperature

$$
T(t) = T_r + (T_0 - T_r)\,e^{-kt}
$$

and it reaches a temperature $T_d$ at which it is only just warm after

$$
t_d = \frac{1}{k} \ln \frac{T_0 - T_r}{T_d - T_r}
$$

```include
file: method.md
```

## Results

[Table 1](#fits) has the $k$ that fits each cup best, and the time that it took to get to 50 °C. [Figure 1](#model) shows the model.

```table
file: results.csv
columns:
  - cup: Cup
  - k: k per minute
  - minutes: Minutes to 50 °C
```

: <a id="fits"></a>What fits each cup best

```vega-lite
{
  "description": "The model for the three cups. The one with a lid cools most slowly",
  "width": 440,
  "height": 200,
  "data": { "sequence": { "start": 0, "stop": 61, "step": 1, "as": "t" } },
  "transform": [
    { "calculate": "20 + 70 * exp(-0.029 * datum.t)", "as": "Plain" },
    { "calculate": "20 + 70 * exp(-0.0285 * datum.t)", "as": "Warmed" },
    { "calculate": "20 + 70 * exp(-0.0151 * datum.t)", "as": "With a lid" },
    { "fold": ["Plain", "Warmed", "With a lid"], "as": ["cup", "temperature"] }
  ],
  "mark": "line",
  "encoding": {
    "x": { "field": "t", "type": "quantitative", "title": "Minutes" },
    "y": { "field": "temperature", "type": "quantitative", "title": "°C", "scale": { "zero": false } },
    "color": { "field": "cup", "title": null }
  }
}
```

: <a id="model"></a>The model for the three cups, from 90 °C

## What it means

Most of the heat leaves with the steam, which a lid stops. The walls of the cup matter less, so warming it first helps little. **Put a
lid on it.**
