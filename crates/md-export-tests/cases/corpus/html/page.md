<h1>A <em>heading</em></h1>

Text with <b>bold, <i>both</i></b>, <s>struck</s>, <code>a &lt; b</code>, a <a href="https://example.com" title="Tip">link <b>in bold</b></a> and <u>others</u>.<br>
<!-- A comment --> Next line.

<div>
  <p>A paragraph</p>
  Words between
  <p>Another</p>
</div>

<div>

## Markdown inside

With **bold** and `code`.

- A list with <i>italic</i>
- <b>Bold</b>
  <ol start="4"><li>Four<li>Five</ol>

</div>

<table>
  <caption>What the table is</caption>
  <thead><tr><th>Name</th><th>Holds</th></tr></thead>
  <tr><th>Row</th><td>A <a href="#a-heading">link</a></td></tr>
  <tr><td colspan="2">Merged</td></tr>
  <tr><td>List</td><td><ul><li>One</li><li>Two</li></ul></td></tr>
</table>

<table><tr><td>No</td><td>header</td></tr><tr><td>at</td><td>all</td></tr></table>

> <blockquote>Quote in a quote</blockquote>
>
> <hr>

| Markdown    | table               |
| ----------- | ------------------- |
| <b>Bold</b> | a <code>code</code> |

<pre lang="rust">
let words = "are &lt;kept&gt;";
</pre>

<a href="https://example.org"><h3>Linked heading</h3></a>

<details><summary>Summary</summary>

Under it[^1]

</details>

<script>
  document.write("Never");
</script>
<style>p { color: red }</style>

[^1]: A <b>bold</b> note.
