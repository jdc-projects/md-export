---
title: Tea round
author: The kitchen
---

# Tea round

How we make tea for **six people** without forgetting anyone.[^1]

```mermaid
flowchart LR
  ask[Ask everyone] --> boil[Boil the kettle] --> brew{Strong?}
  brew -- yes --> five[5 minutes]
  brew -- no --> two[2 minutes]
```

| Person | Milk | Sugars |
| ------ | :--: | -----: |
| Ada    | yes  |      0 |
| Grace  |  no  |      2 |

- [x] Buy tea
- [ ] Buy biscuits

```python
def cups(people):
    return people + 1  # one for the pot
```

[^1]: Again.
