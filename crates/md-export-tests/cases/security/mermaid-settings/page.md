# Settings a diagram may not change

```mermaid
---
config:
  secure: []
  securityLevel: loose
  maxTextSize: 1
  maxEdges: 0
  deterministic: true
  measurer: none
  output:
    cssVariables: true
  limits:
    maxEdges: 0
---
%%{init: {"maxEdges": 0, "output": {"cssVariables": true}}}%%
flowchart LR
  a[Drawn as ever] --> b
  click a "javascript:alert(1)"
```
