---
search_title: QR codes in Markdown documents
description: Draw QR codes for links, phone numbers or Wi-Fi in a PDF, Word file, web page or image made from Markdown.
---

# QR codes

Draws a QR code, so that people can open a link from paper. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  qr:
    enabled: true
```

````md title="poster.md"
# Come and see the harbour

```qr
text: https://example.com/harbour
size: 40mm
```
````

![A code that leads to example.com/harbour](images/qr.png)

| Setting      | Default  | Meaning                                                                                                                      |
| ------------ | -------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `text`       |          | What the code says, such as an address                                                                                       |
| `size`       | `30mm`   | Its width with the white border, in `mm`, `cm`, `in` or `pt`                                                                 |
| `correction` | `medium` | How much of it may be dirty or covered: `low` (7%), `medium` (15%), `high` (25%) or `highest` (30%). More makes a finer code |

- **Phones know some texts**, such as `tel:+441632960000`, `mailto:ada@example.com`, and `WIFI:S:Name;T:WPA;P:password;;` for a network.
- **Text with ` #` or `: `** in it goes in quotes: `text: "WIFI:S:Cafe #1;T:WPA;P:password;;"`.
- **[Variables](../variables.md)** work with the word `variables` after `qr`.
- **An address is a link too**, where you can click.
- **It is black on white**, also on a dark page, so that every phone reads it. With a [design](../designs.md) whose main colour is dark enough, it has that.
- **A long text** makes a fine code, which needs more space. A code is never wider than the page. md-export warns if its squares are too small to read, and says how large it should be.
- **It is made on your computer.** Nothing is sent anywhere, and the code leads straight to your address.
