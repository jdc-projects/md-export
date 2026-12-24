# From Mermaid's documentation

## flowchart 5

```mermaid
flowchart LR
    markdown["`This **is** _Markdown_`"]
    newLines["`Line1
    Line 2
    Line 3`"]
    markdown --> newLines
```

## flowchart 6

```mermaid
flowchart TD
    Start --> Stop
```

## flowchart 7

```mermaid
flowchart LR
    Start --> Stop
```

## flowchart 8

```mermaid
flowchart LR
    A[Hard edge] -->|Link text| B(Round edge)
    B --> C{Decision}
    C -->|One| D[Result one]
    C -->|Two| E[Result two]
```

## flowchart 9

```mermaid
flowchart LR
    id1(This is the text in the box)
```

## flowchart 10

```mermaid
flowchart LR
    id1([This is the text in the box])
```

## flowchart 11

```mermaid
flowchart LR
    id1[[This is the text in the box]]
```

## flowchart 12

```mermaid
flowchart LR
    id1[(Database)]
```

## flowchart 13

```mermaid
flowchart LR
    id1((This is the text in the circle))
```

## flowchart 14

```mermaid
flowchart LR
    id1>This is the text in the box]
```

## flowchart 15

```mermaid
flowchart LR
    id1{This is the text in the box}
```

## flowchart 16

```mermaid
flowchart LR
    id1{{This is the text in the box}}
```

## flowchart 17

```mermaid
flowchart TD
    id1[/This is the text in the box/]
```

## flowchart 18

```mermaid
flowchart TD
    id1[\This is the text in the box\]
```

## flowchart 19

```mermaid
flowchart TD
    A[/Christmas\]
```

## flowchart 20

```mermaid
flowchart TD
    B[\Go shopping/]
```

## flowchart 21

```mermaid
flowchart TD
    id1(((This is the text in the circle)))
```

## flowchart 22

```mermaid
flowchart TD
    id1(-This is the text in the ellipse-)
```

## flowchart 23

```mermaid
flowchart RL
    A@{ shape: manual-file, label: "File Handling"}
    B@{ shape: manual-input, label: "User Input"}
    C@{ shape: docs, label: "Multiple Documents"}
    D@{ shape: procs, label: "Process Automation"}
    E@{ shape: paper-tape, label: "Paper Records"}
```

## flowchart 24

```mermaid
flowchart TD
    A@{ shape: rect, label: "This is a process" }
```

## flowchart 25

```mermaid
flowchart TD
    A@{ shape: rounded, label: "This is an event" }
```

## flowchart 26

```mermaid
flowchart TD
    A@{ shape: stadium, label: "Terminal point" }
```

## flowchart 27

```mermaid
flowchart TD
    A@{ shape: subproc, label: "This is a subprocess" }
```

## flowchart 28

```mermaid
flowchart TD
    A@{ shape: cyl, label: "Database" }
```

## flowchart 29

```mermaid
flowchart TD
    A@{ shape: circle, label: "Start" }
```

## flowchart 30

```mermaid
flowchart TD
    A@{ shape: odd, label: "Odd shape" }
```

## flowchart 31

```mermaid
flowchart TD
    A@{ shape: diamond, label: "Decision" }
```

## flowchart 32

```mermaid
flowchart TD
    A@{ shape: hex, label: "Prepare conditional" }
```

## flowchart 33

```mermaid
flowchart TD
    A@{ shape: lean-r, label: "Input/Output" }
```

## flowchart 34

```mermaid
flowchart TD
    A@{ shape: lean-l, label: "Output/Input" }
```

## flowchart 35

```mermaid
flowchart TD
    A@{ shape: datastore, label: "Datastore" }
```

## flowchart 36

```mermaid
flowchart TD
    A@{ shape: trap-b, label: "Priority action" }
```

## flowchart 37

```mermaid
flowchart TD
    A@{ shape: trap-t, label: "Manual operation" }
```

## flowchart 38

```mermaid
flowchart TD
    A@{ shape: dbl-circ, label: "Stop" }
```

## flowchart 39

```mermaid
flowchart TD
    A@{ shape: text, label: "This is a text block" }
```

## flowchart 40

```mermaid
flowchart TD
    A@{ shape: notch-rect, label: "Card" }
```

## flowchart 41

```mermaid
flowchart TD
    A@{ shape: lin-rect, label: "Lined process" }
```

## flowchart 42

```mermaid
flowchart TD
    A@{ shape: sm-circ, label: "Small start" }
```

## flowchart 43

```mermaid
flowchart TD
    A@{ shape: framed-circle, label: "Stop" }
```

## flowchart 44

```mermaid
flowchart TD
    A@{ shape: fork, label: "Fork or Join" }
```

## flowchart 45

```mermaid
flowchart TD
    A@{ shape: hourglass, label: "Collate" }
```

## flowchart 46

```mermaid
flowchart TD
    A@{ shape: comment, label: "Comment" }
```

## flowchart 47

```mermaid
flowchart TD
    A@{ shape: brace-r, label: "Comment" }
```

## flowchart 48

```mermaid
flowchart TD
    A@{ shape: braces, label: "Comment" }
```

## flowchart 49

```mermaid
flowchart TD
    A@{ shape: bolt, label: "Communication link" }
```

## flowchart 50

```mermaid
flowchart TD
    A@{ shape: doc, label: "Document" }
```

## flowchart 51

```mermaid
flowchart TD
    A@{ shape: delay, label: "Delay" }
```

## flowchart 52

```mermaid
flowchart TD
    A@{ shape: das, label: "Direct access storage" }
```

## flowchart 53

```mermaid
flowchart TD
    A@{ shape: lin-cyl, label: "Disk storage" }
```

## flowchart 54

```mermaid
flowchart TD
    A@{ shape: curv-trap, label: "Display" }
```

## flowchart 55

```mermaid
flowchart TD
    A@{ shape: div-rect, label: "Divided process" }
```

## flowchart 56

```mermaid
flowchart TD
    A@{ shape: tri, label: "Extract" }
```

## flowchart 57

```mermaid
flowchart TD
    A@{ shape: win-pane, label: "Internal storage" }
```

## flowchart 58

```mermaid
flowchart TD
    A@{ shape: f-circ, label: "Junction" }
```

## flowchart 59

```mermaid
flowchart TD
    A@{ shape: lin-doc, label: "Lined document" }
```

## flowchart 60

```mermaid
flowchart TD
    A@{ shape: notch-pent, label: "Loop limit" }
```

## flowchart 61

```mermaid
flowchart TD
    A@{ shape: flip-tri, label: "Manual file" }
```

## flowchart 62

```mermaid
flowchart TD
    A@{ shape: sl-rect, label: "Manual input" }
```

## flowchart 63

```mermaid
flowchart TD
    A@{ shape: docs, label: "Multiple documents" }
```

## flowchart 64

```mermaid
flowchart TD
    A@{ shape: processes, label: "Multiple processes" }
```

## flowchart 65

```mermaid
flowchart TD
    A@{ shape: flag, label: "Paper tape" }
```

## flowchart 66

```mermaid
flowchart TD
    A@{ shape: bow-rect, label: "Stored data" }
```

## flowchart 67

```mermaid
flowchart TD
    A@{ shape: cross-circ, label: "Summary" }
```

## flowchart 68

```mermaid
flowchart TD
    A@{ shape: tag-doc, label: "Tagged document" }
```

## flowchart 69

```mermaid
flowchart TD
    A@{ shape: tag-rect, label: "Tagged process" }
```

## flowchart 72

```mermaid
flowchart LR
    A-->B
```

## flowchart 73

```mermaid
flowchart LR
    A --- B
```

## flowchart 74

```mermaid
flowchart LR
    A-- This is the text! ---B
```

## flowchart 75

```mermaid
flowchart LR
    A---|This is the text|B
```

## flowchart 76

```mermaid
flowchart LR
    A-->|text|B
```

## flowchart 77

```mermaid
flowchart LR
    A-- text -->B
```

## flowchart 78

```mermaid
flowchart LR
   A-.->B;
```

## flowchart 79

```mermaid
flowchart LR
   A-. text .-> B
```

## flowchart 80

```mermaid
flowchart LR
   A ==> B
```

## flowchart 81

```mermaid
flowchart LR
   A == text ==> B
```

## flowchart 82

```mermaid
flowchart LR
    A ~~~ B
```

## flowchart 83

```mermaid
flowchart LR
   A -- text --> B -- text2 --> C
```

## flowchart 84

```mermaid
flowchart LR
   a --> b & c--> d
```

## flowchart 85

```mermaid
flowchart TB
    A & B--> C & D
```

## flowchart 86

```mermaid
flowchart TB
    A --> C
    A --> D
    B --> C
    B --> D
```

## flowchart 87

```mermaid
flowchart LR
  A e1@--> B
```

## flowchart 88

```mermaid
flowchart LR
  A e1@==> B
  e1@{ animate: true }
```

## flowchart 89

```mermaid
flowchart LR
  A e1@--> B
  e1@{ animation: fast }
```

## flowchart 91

```mermaid
flowchart LR
  Client e1@--> API
  API e2@--> Cache
  Cache e3@-->|miss| DB
  DB e4@--> API
  API e5@--> Client
  e1@{ step: 1 }
  e2@{ step: 2 }
  e3@{ step: 3 }
  e4@{ step: 4 }
  e5@{ step: 5 }
```

## flowchart 92

```mermaid
---
config:
  flowchart:
    stepDuration: 0.5
---
flowchart LR
  Client e1@--> API
  API e2@--> Client
  e1@{ step: 1 }
  e2@{ step: 2 }
```

## flowchart 93

```mermaid
flowchart LR
    A --o B
```

## flowchart 94

```mermaid
flowchart LR
    A --x B
```

## flowchart 95

```mermaid
flowchart LR
    A o--o B
    B <--> C
    C x--x D
```

## flowchart 96

```mermaid
flowchart TD
    A[Start] --> B{Is it?}
    B -->|Yes| C[OK]
    C --> D[Rethink]
    D --> B
    B ---->|No| E[End]
```

## flowchart 97

```mermaid
flowchart TD
    A[Start] --> B{Is it?}
    B -- Yes --> C[OK]
    C --> D[Rethink]
    D --> B
    B -- No ----> E[End]
```

## flowchart 98

```mermaid
flowchart LR
    id1["This is the (text) in the box"]
```

## flowchart 99

```mermaid
flowchart LR
        A["A double quote:#quot;"] --> B["A dec char:#9829;"]
```

## flowchart 100

```mermaid
flowchart TB
    c1-->a2
    subgraph one
    a1-->a2
    end
    subgraph two
    b1-->b2
    end
    subgraph three
    c1-->c2
    end
```

## flowchart 101

```mermaid
flowchart TB
    c1-->a2
    subgraph ide1 [one]
    a1-->a2
    end
```

## flowchart 102

```mermaid
flowchart TB
    c1-->a2
    subgraph one
    a1-->a2
    end
    subgraph two
    b1-->b2
    end
    subgraph three
    c1-->c2
    end
    one --> two
    three --> two
    two --> c2
```

## flowchart 103

```mermaid
flowchart LR
  subgraph TOP
    direction TB
    subgraph B1
        direction RL
        i1 -->f1
    end
    subgraph B2
        direction BT
        i2 -->f2
    end
  end
  A --> TOP --> B
  B1 --> B2
```

## flowchart 104

```mermaid
flowchart LR
    subgraph subgraph1
        direction TB
        top1[top] --> bottom1[bottom]
    end
    subgraph subgraph2
        direction TB
        top2[top] --> bottom2[bottom]
    end
    %% ^ These subgraphs are identical, except for the links to them:

    %% Link *to* subgraph1: subgraph1 direction is maintained
    outside --> subgraph1
    %% Link *within* subgraph2:
    %% subgraph2 inherits the direction of the top-level graph (LR)
    outside ---> top2
```

## flowchart 105

```mermaid
flowchart TD
    Start --> one
    subgraph one [My Group]
        A --> B
        B --> C
    end
    one --> End
    one@{ view: collapsed }
```

## flowchart 106

```mermaid
flowchart LR
subgraph "One"
  a("`The **cat**
  in the hat`") -- "edge label" --> b{{"`The **dog** in the hog`"}}
end
subgraph "`**Two**`"
  c("`The **cat**
  in the hat`") -- "`Bold **edge label**`" --> d("The dog in the hog")
end
```

## flowchart 108

```mermaid
flowchart LR
    A-->B
    B-->C
    C-->D
    D-->E
    click A "https://www.github.com" _blank
    click B "https://www.github.com" "Open this in a new tab" _blank
    click C href "https://www.github.com" _blank
    click D href "https://www.github.com" "Open this in a new tab" _blank
```

## flowchart 109

```mermaid
flowchart LR
%% this is a comment A -- text --> B{node}
   A -- text --> B -- text2 --> C
```

## flowchart 110

```mermaid
flowchart LR
    A e1@==> B
    A e2@--> C
    e1@{ curve: linear }
    e2@{ curve: natural }
```

## flowchart 111

```mermaid
flowchart LR
    id1(Start)-->id2(Stop)
    style id1 fill:#f9f,stroke:#333,stroke-width:4px
    style id2 fill:#bbf,stroke:#f66,stroke-width:2px,color:#fff,stroke-dasharray: 5 5
```

## flowchart 112

```mermaid
flowchart LR
    A:::someclass --> B
    classDef someclass fill:#f96
```

## flowchart 113

```mermaid
flowchart LR
    A:::foo & B:::bar --> C:::foobar
    classDef foo stroke:#f00
    classDef bar stroke:#0f0
    classDef foobar stroke:#00f
```

## flowchart 114

```mermaid
flowchart LR
    A:::myStyle --> B
    classDef myStyle fill:#ff0000,stroke:#ffff00,stroke-width:4px
```

## gantt 1

```mermaid
gantt
    title A Gantt Diagram
    dateFormat YYYY-MM-DD
    section Section
        A task          :a1, 2014-01-01, 30d
        Another task    :after a1, 20d
    section Another
        Task in Another :2014-01-12, 12d
        another task    :24d
```

## gantt 2

```mermaid
gantt
    dateFormat  YYYY-MM-DD
    title       Adding GANTT diagram functionality to mermaid
    excludes    weekends
    %% (`excludes` accepts specific dates in YYYY-MM-DD format, days of the week ("sunday") or "weekends", but not the word "weekdays".)

    section A section
    Completed task            :done,    des1, 2014-01-06,2014-01-08
    Active task               :active,  des2, 2014-01-09, 3d
    Future task               :         des3, after des2, 5d
    Future task2              :         des4, after des3, 5d

    section Critical tasks
    Completed task in the critical line :crit, done, 2014-01-06,24h
    Implement parser and jison          :crit, done, after des1, 2d
    Create tests for parser             :crit, active, 3d
    Future task in critical line        :crit, 5d
    Create tests for renderer           :2d
    Add to mermaid                      :until isadded
    Functionality added                 :milestone, isadded, 2014-01-25, 0d

    section Documentation
    Describe gantt syntax               :active, a1, after des1, 3d
    Add gantt diagram to demo page      :after a1  , 20h
    Add another diagram to demo page    :doc1, after a1  , 48h

    section Last section
    Describe gantt syntax               :after doc1, 3d
    Add gantt diagram to demo page      :20h
    Add another diagram to demo page    :48h
```

## gantt 3

```mermaid
gantt
    apple :a, 2017-07-20, 1w
    banana :crit, b, 2017-07-23, 1d
    cherry :active, c, after b a, 1d
    kiwi   :d, 2017-07-20, until b c
```

## gantt 4

```mermaid
gantt
    title A Gantt Diagram Excluding Fri - Sat weekends
    dateFormat YYYY-MM-DD
    excludes weekends
    weekend friday
    section Section
        A task          :a1, 2024-01-01, 30d
        Another task    :after a1, 20d
```

## gantt 5

```mermaid
gantt
    dateFormat HH:mm
    axisFormat %H:%M
    Initial milestone : milestone, m1, 17:49, 2m
    Task A : 10m
    Task B : 5m
    Final milestone : milestone, m2, 18:08, 4m
```

## gantt 6

```mermaid
gantt
    dateFormat HH:mm
    axisFormat %H:%M
    Initial vert : vert, v1, 17:30, 2m
    Task A : 3m
    Task B : 8m
    Final vert : vert, v2, 17:58, 4m
```

## gantt 7

```mermaid
gantt
  title A Gantt Diagram
  dateFormat   YYYY-MM-DD
  axisFormat   %m-%d
  tickInterval 1week
  weekday      monday
  excludes     weekends

  section Section
  A task           : a1, 2022-10-01, 30d
  Another task     : after a1, 20d
  section Another
  Task in sec      : 2022-10-20, 12d
  another task     : 24d
```

## gantt 8

```mermaid
---
displayMode: compact
---
gantt
    title A Gantt Diagram
    dateFormat  YYYY-MM-DD

    section Section
    A task           :a1, 2014-01-01, 30d
    Another task     :a2, 2014-01-20, 25d
    Another one      :a3, 2014-02-10, 20d
```

## gantt 9

```mermaid
gantt
    title A Gantt Diagram
    %% This is a comment
    dateFormat YYYY-MM-DD
    section Section
        A task          :a1, 2014-01-01, 30d
        Another task    :after a1, 20d
    section Another
        Task in Another :2014-01-12, 12d
        another task    :24d
```

## gantt 10

```mermaid
gantt
    title Git Issues - days since last update
    dateFormat X
    axisFormat %s
    section Issue19062
    71   : 0, 71
    section Issue19401
    36   : 0, 36
    section Issue193
    34   : 0, 34
    section Issue7441
    9    : 0, 9
    section Issue1300
    5    : 0, 5
```

## gantt 11

```mermaid
---
# Frontmatter config, YAML comments
title: Ignored if specified in chart
displayMode: compact # gantt specific setting but works at this level too
config:
  # theme: forest
  themeVariables:
    activeTaskBkgColor: CadetBlue # the `active` task (item36)
    activeTaskBorderColor: CadetBlue
    vertLineColor: red # the `vert` markers
  gantt:
    useWidth: 400
    rightPadding: 0
    topAxis: true # false
    numberSectionStyles: 2
---
gantt
    title Timeline - Gantt Sampler
    dateFormat YYYY
    axisFormat %y
    %% this next line doesn't recognise 'decade' or 'year', but will silently ignore
    tickInterval 1decade

    section Issue19062
    71   :            item71, 1900, 1930
    section Issue19401
    36   : active,    item36, 1913, 1935
    section Issue1300
    94   :            item94, 1910, 1915
    5    :            item5,  1920, 1925
    0    : milestone, item0,  1918, 1s
    9    : vert,              1906, 1s
    64   : vert,              1923, 1s
```

## gitgraph 1

```mermaid
---
title: Example Git diagram
---
gitGraph
   commit
   commit
   branch develop
   checkout develop
   commit
   commit
   checkout main
   merge develop
   commit
   commit
```

## gitgraph 2

```mermaid
gitGraph
       commit
       commit
       commit
```

## gitgraph 3

```mermaid
gitGraph
       commit id: "Alpha"
       commit id: "Beta"
       commit id: "Gamma"
```

## gitgraph 4

```mermaid
gitGraph
       commit id: "Normal"
       commit
       commit id: "Reverse" type: REVERSE
       commit
       commit id: "Highlight" type: HIGHLIGHT
       commit
```

## gitgraph 5

```mermaid
gitGraph
       commit
       commit id: "Normal" tag: "v1.0.0"
       commit
       commit id: "Reverse" type: REVERSE tag: "RC_1"
       commit
       commit id: "Highlight" type: HIGHLIGHT tag: "8.8.4"
       commit
```

## gitgraph 6

```mermaid
gitGraph
       commit
       commit
       branch develop
       commit
       commit
       commit
```

## gitgraph 7

```mermaid
gitGraph
       commit
       commit
       branch develop
       commit
       commit
       commit
       checkout main
       commit
       commit
```

## gitgraph 8

```mermaid
gitGraph
       commit
       commit
       branch develop
       commit
       commit
       commit
       checkout main
       commit
       commit
       merge develop
       commit
       commit
```

## gitgraph 9

```mermaid
gitGraph
       commit id: "1"
       commit id: "2"
       branch nice_feature
       checkout nice_feature
       commit id: "3"
       checkout main
       commit id: "4"
       checkout nice_feature
       branch very_nice_feature
       checkout very_nice_feature
       commit id: "5"
       checkout main
       commit id: "6"
       checkout nice_feature
       commit id: "7"
       checkout main
       merge nice_feature id: "customID" tag: "customTag" type: REVERSE
       checkout very_nice_feature
       commit id: "8"
       checkout main
       commit id: "9"
```

## gitgraph 10

```mermaid
gitGraph
        commit id: "ZERO"
        branch develop
        branch release
        commit id:"A"
        checkout main
        commit id:"ONE"
        checkout develop
        commit id:"B"
        checkout main
        merge develop id:"MERGE"
        commit id:"TWO"
        checkout release
        cherry-pick id:"MERGE" parent:"B"
        commit id:"THREE"
        checkout develop
        commit id:"C"
```
