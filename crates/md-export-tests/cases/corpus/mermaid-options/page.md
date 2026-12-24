The neo theme with shadows, red lines and wide spaces:

```mermaid
flowchart LR
  First --> Second
  First --> Other
```

The diagram's own theme wins:

```mermaid
---
config:
  theme: neutral
---
flowchart LR
  First --> Second
```
