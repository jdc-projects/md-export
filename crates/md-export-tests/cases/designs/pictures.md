# Diagrams and charts

flow

```mermaid
flowchart LR
 A[Start] --> B{OK?} -->|yes| C[Go]
 subgraph Team
  D[(Data)] --> E([End])
 end
 C --> D
```

seq

```mermaid
sequenceDiagram
 Ada->>Grace: Tea?
 Note right of Grace: Thinks
 loop Daily
 Grace-->>Ada: Yes
 end
```

class

```mermaid
classDiagram
 Animal <|-- Duck
 Animal : +int age
 class Duck{ +swim() }
```

state

```mermaid
stateDiagram-v2
 [*] --> Still
 Still --> Moving
 state Moving {
  Slow --> Fast
 }
 Moving --> [*]
```

er

```mermaid
erDiagram
 CUSTOMER ||--o{ ORDER : places
 ORDER { int id
 string name }
```

gantt

```mermaid
gantt
 dateFormat YYYY-MM-DD
 section A
 One :done, a1, 2026-01-01, 10d
 Two :active, after a1, 10d
 section B
 Three :crit, 2026-01-12, 8d
 Four : 2026-01-15, 9d
```

pie

```mermaid
pie title Pets
 "Dogs" : 38
 "Cats" : 30
 "Rats" : 15
 "Birds" : 10
 "Fish" : 7
```

git

```mermaid
gitGraph
 commit
 branch dev
 commit
 commit
 checkout main
 commit
 merge dev
 branch fix
 commit
```

mind

```mermaid
mindmap
 root((Tea))
  Green
   Sencha
  Black
   Assam
  White
  Herbal
```

time

```mermaid
timeline
 title History
 2002 : LinkedIn
 2004 : Facebook : Google
 2005 : YouTube
 2006 : Twitter
```

xy

```mermaid
xychart-beta
 title "Sales"
 x-axis [jan, feb, mar]
 y-axis "Total" 0 --> 100
 bar [50, 60, 75]
 line [40, 55, 80]
```

quad

```mermaid
quadrantChart
 title Reach
 x-axis Low --> High
 y-axis Low --> High
 quadrant-1 Expand
 quadrant-2 Promote
 quadrant-3 Rethink
 quadrant-4 Improve
 A: [0.3, 0.6]
 B: [0.7, 0.3]
```

journey

```mermaid
journey
 title Day
 section Work
  Tea: 5: Me
  Code: 3: Me, Cat
 section Home
  Rest: 5: Me
```

sankey

```mermaid
sankey-beta
 A,B,10
 A,C,5
 B,D,8
 C,D,4
```

kanban

```mermaid
kanban
 Todo
  a[Write]
 Doing
  b[Read]
 Done
  c[Rest]
```

radar

```mermaid
radar-beta
 axis a["A"], b["B"], c["C"], d["D"]
 curve x["X"]{3,4,2,5}
 curve y["Y"]{5,2,4,3}
```

venn

```mermaid
venn-beta
 title Teams
 set A["Tea"]
 set B["Coffee"]
 union A,B["Both"]
```

treemap

```mermaid
treemap-beta
 "Drinks"
  "Tea": 30
  "Coffee": 20
 "Food"
  "Cake": 15
```

packet

```mermaid
packet-beta
 0-15: "Source"
 16-31: "Target"
 32-63: "Number"
```

requirement

```mermaid
requirementDiagram
 requirement tea {
 id: 1
 text: hot
 risk: high
 verifymethod: test
 }
 element cup {
 type: thing
 }
 cup - satisfies -> tea
```

block

```mermaid
block-beta
 columns 2
 a["One"] b["Two"]
 a --> b
```

architecture

```mermaid
architecture-beta
 group api(cloud)[API]
 service db(database)[Data] in api
 service web(server)[Web] in api
 db:L -- R:web
```

c4

```mermaid
C4Context
 Person(a, "Reader")
 System(b, "Library")
 Rel(a, b, "Uses")
```

usecase

```mermaid
usecase
 actor Ada
 Ada --> "Make tea"
```

own

```mermaid
---
config:
  theme: forest
---
flowchart LR
 A[forest] --> B
```

ownstyle

```mermaid
flowchart LR
 A[orange] --> B
 style A fill:#ffa500,stroke:#000
```

bar

```vega-lite
{"mark": "bar", "data": {"values": [{"q": "Q1", "k": "Tea", "v": 2}, {"q": "Q2", "k": "Tea", "v": 5}, {"q": "Q3", "k": "Tea", "v": 8}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "v", "type": "quantitative"}}}
```

stack

```vega-lite
{"mark": "bar", "data": {"values": [{"q": "Q1", "k": "Tea", "v": 2}, {"q": "Q1", "k": "Coffee", "v": 7}, {"q": "Q1", "k": "Milk", "v": 5}, {"q": "Q1", "k": "Juice", "v": 3}, {"q": "Q1", "k": "Water", "v": 8}, {"q": "Q1", "k": "Cola", "v": 6}, {"q": "Q1", "k": "Soup", "v": 4}, {"q": "Q2", "k": "Tea", "v": 5}, {"q": "Q2", "k": "Coffee", "v": 3}, {"q": "Q2", "k": "Milk", "v": 8}, {"q": "Q2", "k": "Juice", "v": 6}, {"q": "Q2", "k": "Water", "v": 4}, {"q": "Q2", "k": "Cola", "v": 2}, {"q": "Q2", "k": "Soup", "v": 7}, {"q": "Q3", "k": "Tea", "v": 8}, {"q": "Q3", "k": "Coffee", "v": 6}, {"q": "Q3", "k": "Milk", "v": 4}, {"q": "Q3", "k": "Juice", "v": 2}, {"q": "Q3", "k": "Water", "v": 7}, {"q": "Q3", "k": "Cola", "v": 5}, {"q": "Q3", "k": "Soup", "v": 3}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "v", "type": "quantitative"}, "color": {"field": "k"}}}
```

line

```vega-lite
{"mark": "line", "data": {"values": [{"q": "Q1", "k": "Tea", "v": 2}, {"q": "Q1", "k": "Coffee", "v": 7}, {"q": "Q1", "k": "Milk", "v": 5}, {"q": "Q1", "k": "Juice", "v": 3}, {"q": "Q1", "k": "Water", "v": 8}, {"q": "Q1", "k": "Cola", "v": 6}, {"q": "Q1", "k": "Soup", "v": 4}, {"q": "Q2", "k": "Tea", "v": 5}, {"q": "Q2", "k": "Coffee", "v": 3}, {"q": "Q2", "k": "Milk", "v": 8}, {"q": "Q2", "k": "Juice", "v": 6}, {"q": "Q2", "k": "Water", "v": 4}, {"q": "Q2", "k": "Cola", "v": 2}, {"q": "Q2", "k": "Soup", "v": 7}, {"q": "Q3", "k": "Tea", "v": 8}, {"q": "Q3", "k": "Coffee", "v": 6}, {"q": "Q3", "k": "Milk", "v": 4}, {"q": "Q3", "k": "Juice", "v": 2}, {"q": "Q3", "k": "Water", "v": 7}, {"q": "Q3", "k": "Cola", "v": 5}, {"q": "Q3", "k": "Soup", "v": 3}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "v", "type": "quantitative"}, "color": {"field": "k"}}}
```

heat

```vega-lite
{"mark": "rect", "data": {"values": [{"q": "Q1", "k": "Tea", "v": 2}, {"q": "Q1", "k": "Coffee", "v": 7}, {"q": "Q1", "k": "Milk", "v": 5}, {"q": "Q1", "k": "Juice", "v": 3}, {"q": "Q1", "k": "Water", "v": 8}, {"q": "Q1", "k": "Cola", "v": 6}, {"q": "Q1", "k": "Soup", "v": 4}, {"q": "Q2", "k": "Tea", "v": 5}, {"q": "Q2", "k": "Coffee", "v": 3}, {"q": "Q2", "k": "Milk", "v": 8}, {"q": "Q2", "k": "Juice", "v": 6}, {"q": "Q2", "k": "Water", "v": 4}, {"q": "Q2", "k": "Cola", "v": 2}, {"q": "Q2", "k": "Soup", "v": 7}, {"q": "Q3", "k": "Tea", "v": 8}, {"q": "Q3", "k": "Coffee", "v": 6}, {"q": "Q3", "k": "Milk", "v": 4}, {"q": "Q3", "k": "Juice", "v": 2}, {"q": "Q3", "k": "Water", "v": 7}, {"q": "Q3", "k": "Cola", "v": 5}, {"q": "Q3", "k": "Soup", "v": 3}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "k"}, "color": {"field": "v", "type": "quantitative"}}}
```

steps

```vega-lite
{"mark": "bar", "data": {"values": [{"q": "a", "v": 2}, {"q": "b", "v": 3}, {"q": "c", "v": 4}, {"q": "d", "v": 5}, {"q": "e", "v": 6}, {"q": "f", "v": 7}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "v", "type": "quantitative"}, "color": {"field": "q", "type": "ordinal"}}}
```

bins

```vega-lite
{"mark": "bar", "data": {"values": [{"q": "a", "v": 2}, {"q": "b", "v": 12}, {"q": "c", "v": 22}, {"q": "d", "v": 32}, {"q": "e", "v": 42}]}, "encoding": {"x": {"field": "q"}, "y": {"field": "v", "type": "quantitative"}, "color": {"field": "v", "bin": true, "type": "quantitative"}}}
```
