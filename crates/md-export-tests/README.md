# Black-box tests

Run with `mise run test`. Each `cases/<suite>/<name>/case.toml` is one test:

```toml
args = ["--version"]        # run in the case's own directory

[expect]
code = 0
stdout = ["md-export "]     # each must appear; an empty list means no output at all
stderr = []
```
