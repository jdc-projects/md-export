# A renderer that says what is in the document, and the data of each node.
import base64, json, sys

SHOWN = ["names", "newPage", "landscape", "space", "file", "look", "marker", "style"]


def lines(node):
    data = node.get("data", {})
    said = [f"{name}={data[name]}" for name in SHOWN if name in data and name != "look"]
    yield " ".join([node["type"], *filter(None, [node.get("value"), node.get("meta")]), *said, *(["look"] if "look" in data else [])])
    for child in node.get("children", []):
        yield from lines(child)


text = "; ".join(lines(json.load(sys.stdin.buffer)["document"]))
print(json.dumps({"contract": 1, "output": base64.b64encode(text.encode()).decode()}))
