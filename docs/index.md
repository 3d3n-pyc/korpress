# korpress

A fast HTML, CSS and JS minifier for Python, written in Rust. It removes
comments and whitespace and applies safe rewrites, so your files are smaller
and mean the same thing.

## Status

Alpha. The API may change before 1.0. The three minifiers are written by hand,
with no parser dependency.

## Install

Python 3.10 and later. Only alphas are published, so pass `--pre`:

```sh
pip install --pre korpress
```

## Example

```python
import korpress

korpress.minify_css("a { color : red ; margin : 0px }")  # 'a{color:red;margin:0}'
korpress.minify_js("var a = 1 ; // hi\nvar b = a + 1")     # 'var a=1;var b=a+1'
korpress.minify_html("<div>\n  <p> Hello  <b>you</b> </p>\n</div>")  # '<div><p>Hello <b>you</b></p></div>'
korpress.minify_file("app.css", "app.min.css")           # returns (bytes_before, bytes_after)
```

## What it never does

- **No renaming.** Variable, function, class and id names stay as you wrote
  them.
- **No rewriting of what code means.** There is no AST, no dead code removal,
  no CSS rule merging and no HTML tag omission. korpress removes what is
  useless, and keeps line breaks that JavaScript needs.

So the result is smaller than the source, but not as small as what a tool like
terser or esbuild can give. See [Limits and safety](limits.md).

## Where to start

- [Tutorial](tutorial.md): minify a small site step by step.
- [Command line](cli.md): `korpress site/ -o dist/`.
- Guide: [HTML](html.md), [CSS](css.md), [JavaScript](js.md), and
  [limits and safety](limits.md).
- [With Korvex](korvex.md) and [from Rust](rust.md).
- [Glossary](glossary.md) and [for AI assistants](ai.md).
- [Reference](reference/korpress.md): every public name, built from the
  docstrings.
- [Source code](https://github.com/3d3n-pyc/korpress) and
  [changelog](https://github.com/3d3n-pyc/korpress/blob/main/CHANGELOG.md).
