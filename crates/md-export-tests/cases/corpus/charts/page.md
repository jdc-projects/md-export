# Charts

```vega-lite
{
 "title": "Bars & <things>",
 "data": {
  "values": [
   {
    "a": "A",
    "b": 28
   },
   {
    "a": "B",
    "b": 55
   },
   {
    "a": "C",
    "b": 43
   },
   {
    "a": "D",
    "b": 91
   },
   {
    "a": "E",
    "b": 81
   },
   {
    "a": "F",
    "b": 53
   }
  ]
 },
 "mark": "bar",
 "encoding": {
  "x": {
   "field": "a",
   "axis": {
    "labelAngle": 0
   }
  },
  "y": {
   "field": "b",
   "type": "quantitative",
   "title": "Amount (\u00a3)"
  }
 }
}
```

```vega-lite
{
 "description": "Two lines",
 "width": 400,
 "height": 150,
 "data": {
  "values": [
   {
    "d": "2026-01-01",
    "s": "Tea",
    "v": 10
   },
   {
    "d": "2026-01-01",
    "s": "Coffee, long",
    "v": 23
   },
   {
    "d": "2026-02-01",
    "s": "Tea",
    "v": 17
   },
   {
    "d": "2026-02-01",
    "s": "Coffee, long",
    "v": 7
   },
   {
    "d": "2026-03-01",
    "s": "Tea",
    "v": 24
   },
   {
    "d": "2026-03-01",
    "s": "Coffee, long",
    "v": 14
   },
   {
    "d": "2026-04-01",
    "s": "Tea",
    "v": 8
   },
   {
    "d": "2026-04-01",
    "s": "Coffee, long",
    "v": 21
   },
   {
    "d": "2026-05-01",
    "s": "Tea",
    "v": 15
   },
   {
    "d": "2026-05-01",
    "s": "Coffee, long",
    "v": 5
   },
   {
    "d": "2026-06-01",
    "s": "Tea",
    "v": 22
   },
   {
    "d": "2026-06-01",
    "s": "Coffee, long",
    "v": 12
   },
   {
    "d": "2026-07-01",
    "s": "Tea",
    "v": 6
   },
   {
    "d": "2026-07-01",
    "s": "Coffee, long",
    "v": 19
   },
   {
    "d": "2026-08-01",
    "s": "Tea",
    "v": 13
   },
   {
    "d": "2026-08-01",
    "s": "Coffee, long",
    "v": 3
   },
   {
    "d": "2026-09-01",
    "s": "Tea",
    "v": 20
   },
   {
    "d": "2026-09-01",
    "s": "Coffee, long",
    "v": 10
   },
   {
    "d": "2026-10-01",
    "s": "Tea",
    "v": 4
   },
   {
    "d": "2026-10-01",
    "s": "Coffee, long",
    "v": 17
   },
   {
    "d": "2026-11-01",
    "s": "Tea",
    "v": 11
   },
   {
    "d": "2026-11-01",
    "s": "Coffee, long",
    "v": 24
   },
   {
    "d": "2026-12-01",
    "s": "Tea",
    "v": 18
   },
   {
    "d": "2026-12-01",
    "s": "Coffee, long",
    "v": 8
   }
  ]
 },
 "mark": {
  "type": "line",
  "point": true
 },
 "encoding": {
  "x": {
   "field": "d",
   "type": "temporal",
   "axis": {
    "format": "%b %Y"
   }
  },
  "y": {
   "field": "v",
   "type": "quantitative"
  },
  "color": {
   "field": "s"
  }
 }
}
```

```vega-lite
{
 "data": {
  "values": [
   {
    "c": "a",
    "v": 4
   },
   {
    "c": "b",
    "v": 6
   },
   {
    "c": "c",
    "v": 10
   }
  ]
 },
 "mark": {
  "type": "arc",
  "innerRadius": 40
 },
 "encoding": {
  "theta": {
   "field": "v",
   "type": "quantitative"
  },
  "color": {
   "field": "c"
  }
 },
 "height": 150
}
```

```vega-lite
{
 "data": {
  "url": "data/cars.csv"
 },
 "mark": "point",
 "encoding": {
  "x": {
   "field": "hp",
   "type": "quantitative"
  },
  "y": {
   "field": "mpg",
   "type": "quantitative"
  },
  "tooltip": {
   "field": "mpg"
  }
 },
 "width": 200,
 "height": 120
}
```

```vega-lite
{
 "data": {
  "values": [
   {
    "d": "2026-01-01",
    "s": "Tea",
    "v": 10
   },
   {
    "d": "2026-01-01",
    "s": "Coffee, long",
    "v": 23
   },
   {
    "d": "2026-02-01",
    "s": "Tea",
    "v": 17
   },
   {
    "d": "2026-02-01",
    "s": "Coffee, long",
    "v": 7
   },
   {
    "d": "2026-03-01",
    "s": "Tea",
    "v": 24
   },
   {
    "d": "2026-03-01",
    "s": "Coffee, long",
    "v": 14
   },
   {
    "d": "2026-04-01",
    "s": "Tea",
    "v": 8
   },
   {
    "d": "2026-04-01",
    "s": "Coffee, long",
    "v": 21
   },
   {
    "d": "2026-05-01",
    "s": "Tea",
    "v": 15
   },
   {
    "d": "2026-05-01",
    "s": "Coffee, long",
    "v": 5
   },
   {
    "d": "2026-06-01",
    "s": "Tea",
    "v": 22
   },
   {
    "d": "2026-06-01",
    "s": "Coffee, long",
    "v": 12
   },
   {
    "d": "2026-07-01",
    "s": "Tea",
    "v": 6
   },
   {
    "d": "2026-07-01",
    "s": "Coffee, long",
    "v": 19
   },
   {
    "d": "2026-08-01",
    "s": "Tea",
    "v": 13
   },
   {
    "d": "2026-08-01",
    "s": "Coffee, long",
    "v": 3
   },
   {
    "d": "2026-09-01",
    "s": "Tea",
    "v": 20
   },
   {
    "d": "2026-09-01",
    "s": "Coffee, long",
    "v": 10
   },
   {
    "d": "2026-10-01",
    "s": "Tea",
    "v": 4
   },
   {
    "d": "2026-10-01",
    "s": "Coffee, long",
    "v": 17
   },
   {
    "d": "2026-11-01",
    "s": "Tea",
    "v": 11
   },
   {
    "d": "2026-11-01",
    "s": "Coffee, long",
    "v": 24
   },
   {
    "d": "2026-12-01",
    "s": "Tea",
    "v": 18
   },
   {
    "d": "2026-12-01",
    "s": "Coffee, long",
    "v": 8
   }
  ]
 },
 "facet": {
  "column": {
   "field": "s"
  }
 },
 "spec": {
  "width": 150,
  "height": 100,
  "mark": {
   "type": "rect"
  },
  "encoding": {
   "x": {
    "field": "v",
    "bin": true
   },
   "y": {
    "aggregate": "count"
   },
   "color": {
    "aggregate": "count",
    "type": "quantitative"
   }
  }
 }
}
```

```include
file: data/part.md
```

```vega-lite
{
 "data": { "sequence": { "start": 0, "stop": 40 } },
 "transform": [{ "calculate": "random()", "as": "r" }, { "calculate": "now()", "as": "t" }],
 "width": 200, "height": 60,
 "mark": "point",
 "encoding": { "x": { "field": "data", "type": "quantitative" }, "y": { "field": "r", "type": "quantitative" }, "color": { "field": "t", "type": "temporal", "timeUnit": "yearmonthdatehours" } }
}
```
