# From Mermaid's documentation, with warnings

## agentflow 10

```mermaid
---
config:
  layout: elk
---
agentflow TB
  flow tools["Tools"]
    a["a"]@{ shape: tool }
    b["b"]@{ shape: tool }
  end
```

## architecture 6

```mermaid
architecture
    group api(logos:aws-lambda)[API]

    service db(logos:aws-aurora)[Database] in api
    service disk1(logos:aws-glacier)[Storage] in api
    service disk2(logos:aws-s3)[Storage] in api
    service server(logos:aws-ec2)[Server] in api

    db:L -- R:server
    disk1:T -- B:server
    disk2:T -- B:db
```

## block 29

```mermaid
block
    A
    style A fill#969;
```

## classDiagram 29

```mermaid
classDiagram
class Shape
callback Shape "callbackFunction" "This is a tooltip for a callback"
class Shape2
click Shape2 call callbackFunction() "This is a tooltip for a callback"
```

## classDiagram 30

```mermaid
classDiagram
    class Class01
    class Class02
    callback Class01 "callbackFunction" "Callback tooltip"
    link Class02 "https://www.github.com" "This is a link"
    class Class03
    class Class04
    click Class03 call callbackFunction() "Callback tooltip"
    click Class04 href "https://www.github.com" "This is a link"
```

## entityRelationshipDiagram 23

```mermaid
---
title: Order example
config:
    layout: elk
---
erDiagram
    CUSTOMER ||--o{ ORDER : places
    ORDER ||--|{ LINE-ITEM : contains
    CUSTOMER }|..|{ DELIVERY-ADDRESS : uses
```

## flowchart 70

```mermaid
flowchart TD
    A@{ icon: "fa:user", form: "square", label: "User Icon", pos: "t", h: 60 }
```

## flowchart 71

```mermaid
flowchart TD
  %% My image with a constrained aspect ratio
  A@{ img: "https://mermaid.js.org/favicon.svg", label: "My example image label", pos: "t", h: 60, constraint: "on" }
```

## flowchart 90

```mermaid
flowchart LR
  A e1@--> B
  classDef animate stroke-dasharray: 9,5,stroke-dashoffset: 900,animation: dash 25s linear infinite;
  class e1 animate
```

## flowchart 107

```mermaid
flowchart LR
    A-->B
    B-->C
    C-->D
    click A callback "Tooltip for a callback"
    click B "https://www.github.com" "This is a tooltip for a link"
    click C call callback() "Tooltip for a callback"
    click D href "https://www.github.com" "This is a tooltip for a link"
```

## flowchart 115

```mermaid
flowchart TD
    B["fa:fa-twitter for peace"]
    B-->C[fa:fa-ban forbidden]
    B-->D(fa:fa-spinner)
    B-->E(A fa:fa-camera-retro perhaps?)
```

## flowchart 116

```mermaid
flowchart TD
    B["fa:fa-twitter for peace"]
    B-->C["fab:fa-truck-bold a custom icon"]
```

## gitgraph 15

```mermaid
---
config:
  logLevel: 'debug'
  theme: 'base'
  gitGraph:
    showBranches: true
    showCommitLabel: true
    mainBranchName: 'MetroLine1'
---
      gitGraph
        commit id:"NewYork"
        commit id:"Dallas"
        branch MetroLine2
        commit id:"LosAngeles"
        commit id:"Chicago"
        commit id:"Houston"
        branch MetroLine3
        commit id:"Phoenix"
        commit type: HIGHLIGHT id:"Denver"
        commit id:"Boston"
        checkout MetroLine1
        commit id:"Atlanta"
        merge MetroLine3
        commit id:"Miami"
        commit id:"Washington"
        merge MetroLine2 tag:"MY JUNCTION"
        commit id:"Boston"
        commit id:"Detroit"
        commit type:REVERSE id:"SanFrancisco"
```

## grid layout 1

```mermaid
---
config:
  layout: grid
---
flowchart TB
  A@{ row: 1, column: 1 } --> B@{ row: 1, column: 2 }
  B --> C@{ row: 2, column: 2 }
```

## grid layout 2

```mermaid
---
config:
  layout: grid
---
agentflow
  request["Receive request"]@{ shape: input, row: 1, column: 1 }
  plan["Plan work"]@{ shape: task, row: 1, column: 2  }
  run["Run tool"]@{ shape: tool, row: 1, column: 3  }
  publish["Publish result"]@{ shape: action, row: 1, column: 4  }

  request --> plan --> run --> publish
```

## grid layout 3

```mermaid
---
config:
  layout: grid
  grid:
    columnGap: 300
    placements:
      Draft: { row: 1, column: 1 }
      Review: { row: 1, column: 2 }
      Published: { row: 2, column: 2 }
---
stateDiagram

  Draft --> Review
  Review --> Published
  Review --> Draft : changes requested
```

## grid layout 4

```mermaid
---
config:
  layout: grid
  grid:
   columnGap: 100
   rowGap: 100
   placements:
    Customer: { row: 1, column: 1 }
    Order: {row: 1, column: 2}
    Payment: {row: 2, column: 2}
    Shipment: {row: 1, column: 3}
---
classDiagram
  Customer --> Order : places
  Customer --> Payment : makes
  Order --> Payment : pays with
  Order --> Shipment : creates
```

## grid layout 5

```mermaid
---
config:
  layout: grid
  grid:
   columnGap: 150
   rowGap: 100
   placements:
    CUSTOMER: { row: 1, column: 1 }
    ORDER: { row: 1, column: 2 }
    PAYMENT: { row: 2, column: 2 }
    LINE_ITEM: { row: 1, column: 3 }
---
erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE_ITEM : contains
  ORDER ||--o| PAYMENT : has
```

## grid layout 6

```mermaid
---
config:
  layout: grid
  grid:
   columnGap: 200
---
requirementDiagram
  requirement checkout {
    id: 1
    text: "Customers can complete an order"
    risk: high
    verifymethod: test
  }

  element storefront {
    type: service
    docref: "checkout"
  }

  storefront - satisfies -> checkout
```

## grid layout 7

```mermaid
---
config:
  layout: grid
  grid:
    placements:
      Customer: {row: 2, column: 1}
      Browse: {row: 1, column: 2}
      Checkout: {row: 2, column: 2}
      Track: {row: 3, column: 2}
---
usecase
  actor Customer
  Browse("Browse products")
  Checkout("Complete checkout")
  Track("Track order")

  Customer --> Browse
  Customer --> Checkout
  Customer --> Track
```

## grid layout 8

```mermaid
---
config:
  layout: grid
  grid:
    placements:
      root: {row: 2, column: 2}
      Plan: {row: 1, column: 1}
      Build: {row: 1, column: 3}
      Test: {row: 1, column: 4}
      Deploy: {row: 3, column: 3}
---
mindmap
  root((Release))
    Plan
    Build
      Test
    Deploy
```

## grid layout 9

```mermaid
---
config:
  layout: grid
  grid:
    rowGap: 32
    columnGap: 40
    cellGap: 12
---
flowchart TB
  A@{ row: 1, column: 1 }
  B@{ row: 2, column: 1 }
  C@{ row: 2, column: 2, horizontalAlign: right }
  A --> B
  B --> C
```

## grid layout 10

```mermaid
---
config:
  layout: grid
  grid:
    placements:
      A: { row: 1, column: 1 }
      B: { row: 2, column: 1 }
      C: { row: 2, column: 2 }
---
flowchart TB
  A --> B
  B --> C
```

## grid layout 11

```mermaid
---
config:
  layout: grid
  grid:
    placements:
      service:
        - { row: 1, column: 1 }
        - { row: 1, column: 2 }
---
mindmap
  root((Services))
    service[API]
    service[Worker]
    service[Automatically placed]
```

## grid layout 12

```mermaid
---
config:
  layout: grid
  grid:
    cellGap: 25
---
flowchart TB
  A["Alpha"]@{ row: 1, column: 1, horizontalAlign: left, verticalAlign: bottom }
  B["Beta"]@{ row: 1, column: 1, horizontalAlign: right, verticalAlign: bottom }
  A --> B
```

## grid layout 13

```mermaid
---
config:
  layout: grid
  grid:
    placements:
      A: { row: 1, column: 1 }
      B: { row: 2, column: 1 }
      C: { row: 1, column: 2 }
      G: { row: 1, column: 1 }
---
flowchart TB
  subgraph G["Group One"]
    A["Alpha"]
    B["Beta"]
  end
  C["Peer"]
  A --> C
  B --> C
```

## grid layout 14

```mermaid
---
config:
  layout: grid
  grid:
    curve: rounded
    edgeCornerRadius: 10
---
flowchart TB
  A@{ row: 1, column: 1 } --> B@{ row: 2, column: 2 }
```

## grid layout 15

```mermaid
---
config:
  layout: grid
  grid:
    curve: linear
---
flowchart TB
  A@{ row: 1, column: 1 } --> B@{ row: 2, column: 2 }
```

## mindmap 1

```mermaid
mindmap
  root((mindmap))
    Origins
      Long history
      ::icon(fa fa-book)
      Popularisation
        British popular psychology author Tony Buzan
    Research
      On effectiveness<br/>and features
      On Automatic creation
        Uses
            Creative techniques
            Strategic planning
            Argument mapping
    Tools
      Pen and paper
      Mermaid
```

## mindmap 12

```mermaid
mindmap
    Root
        A
        ::icon(fa fa-book)
        B(B)
        ::icon(fa fa-skull)
```

## quadrantChart 2

```mermaid
---
config:
  quadrantChart:
    chartWidth: 400
    chartHeight: 400
  themeVariables:
    quadrant1TextFill: "ff0000"
---
quadrantChart
  x-axis Urgent --> Not Urgent
  y-axis Not Important --> "Important ❤"
  quadrant-1 Plan
  quadrant-2 Do
  quadrant-3 Delegate
  quadrant-4 Delete
```

## treeView 2

```mermaid
treeView
├── src/
│   ├── App.tsx :::highlight icon(logos:react) ## main component
│   └── index.ts ## entry point
├── .env ## environment variables
├── Dockerfile
└── package.json
```

## treeView 7

```mermaid
---
config:
  treeView:
    showIcons: true
    defaultIconPack: material-icon-theme
    filenameIcons:
      Dockerfile: docker
    extensionIcons:
      .ts: typescript
      .tsx: react-ts
      .txt: none
---
treeView
    src/
        App.tsx
        utils.ts
    Dockerfile
    notes.txt
    README.md
```

## treeView 8

```mermaid
treeView
    src/
        App.tsx icon(logos:react)
        index.js
    package.json
```

## treeView 10

```mermaid
treeView
    my-project/
        src/
            App.tsx :::highlight icon(logos:react) ## main component
            index.js ## entry point
        .env ## environment variables
        Dockerfile
        package.json
```

## usecase 3

```mermaid
usecase
actor Normal("Normal actor")
actor Hollow("Hollow actor")@{ type: hollow }
actor Awesome("Awesome actor")@{ type: awesome }
actor Icon("Registered icon")@{ icon: "fa:user" }
actor Fallback("Missing icon fallback")@{ icon: "not-registered:user" }
Normal --> Manage
Hollow --> Manage
Awesome --> Manage
Icon --> Manage
Fallback --> Manage
```

## usecase 5

```mermaid
usecase
actor Analyst(*Analyst*)
Literal(**Literal markers**)
Priced[Costs 19.95 EUR — VAT included!]
Analyst -- files R&D report --> Literal
Analyst --> Priced
```

## usecase 6

```mermaid
usecase
actor Reviewer("`*Reviewer*`")
Literal("**Literal markers**")
Formatted("`**Formatted label**
with a physical line break`")
Quoted("Show #quot;quoted#quot; text")
Reviewer -- "`opens **form**`" --> Formatted
Reviewer --> Literal
Reviewer --> Quoted
```
