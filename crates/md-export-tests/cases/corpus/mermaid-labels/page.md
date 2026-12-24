# Text in diagrams

```mermaid
flowchart LR
  accTitle: Launch
  accDescr: From plan to orbit
  a["`Plain, **bold**, *italic*`"] --> b[🛠️ Tools & ⚙️ gears] --> c["👩‍🚀 👨‍👩‍👧 🇬🇧 1️⃣"]
  c --> d[Ελληνικά, Кириллица] --> e["é ≤ → ✓ café"]:::code
  classDef code font-family:Courier New
```

Nothing may be lost where fonts are mixed, whichever way the text runs:

```mermaid
flowchart LR
  a["a👩‍🚀b👨‍👩‍👧c🇬🇧d1️⃣e🛠️f"] --> b["`**bold 👩‍🚀** and *italic 🚀* end`"] --> c["שלום, 👩‍🚀 עולם! 🚀 ok"]
```

```mermaid
flowchart LR
  a["abc 👩‍🚀 def 1️⃣ go"]:::em --> b["abc 👩‍🚀 def 1️⃣ go"]:::pt --> c["ab 👩‍🚀 cd"]:::wide --> d["مرحبا (بك) [100] «بك»"]
  classDef em font-size:1.2em
  classDef pt font-size:12pt
  classDef wide letter-spacing:4px
```

> - In a list, in a quote:
>
>   ```Mermaid
>   sequenceDiagram
>     Ann->>Bob: Ready? ⚠️ 📦
>     Bob-->>Ann: Yes 🚀
>   ```
