---
name: korpress
description: Minify HTML, CSS and JavaScript with korpress, the Rust minifier for Python. Use when code imports korpress, or when asked to shrink web assets at build time, for a Korvex app or any other.
---

# korpress

korpress makes HTML, CSS and JavaScript files smaller by removing spaces and
comments. It is written in Rust and has no Python dependencies. Python 3.10
or later. It is Alpha: the API can change before 1.0, so check
`korpress.__version__`.

Only alphas exist, so install with `--pre`: `pip install --pre korpress`.

## The API

Every function takes a `str` and returns a `str`.

```python
from korpress import minify_css, minify_html, minify_js

assert minify_css("a { color : red ; }") == "a{color:red}"
assert minify_js("var total = 1 ;  var count = 2 ;") == "var total=1;var count=2;"

page = "<p>  hi  </p> <!-- note -->\n<style>a { color : red }</style><script>var a = 1 ;</script>"
assert minify_html(page) == "<p>hi</p><style>a{color:red}</style><script>var a=1</script>"
```

`minify(src, kind)` picks the function from `kind` (`"html"`, `"css"` or
`"js"`; anything else raises `ValueError`) and passes extra options on:

```python
from korpress import minify

assert minify("a { color : red ; }", "css") == "a{color:red}"
assert minify("/*! MIT */ a { color : red }", "css", keep_important_comments=False) == "a{color:red}"
```

`minify_file(path, out=None, *, kind=None, **options)` reads a UTF-8 file,
writes the result and returns `(size_before, size_after)` in bytes. Without
`out` it overwrites `path`. Missing folders in `out` are created. `kind` comes
from the extension (`.html .htm .css .js .mjs .cjs`) unless you give it. The
write goes through a temporary file, so a failure never damages the target.

```python
import pathlib
import tempfile

from korpress import minify_file

with tempfile.TemporaryDirectory() as tmp:
    src = pathlib.Path(tmp, "app.js")
    src.write_text("var a = 1 ;\n")
    before, after = minify_file(src, pathlib.Path(tmp, "dist", "app.min.js"))
    assert (before, after) == (12, 8)
```

The command line does the same for files and folders:

```sh
korpress style.css                     # print the result
korpress style.css -o style.min.css    # write a new file
korpress page.html --in-place          # overwrite
korpress src/ -o dist/ --copy          # a folder; --copy also copies images and the rest
echo 'var a = 1 ;' | korpress -t js    # stdin needs --type html|css|js
```

Several files or a folder need `--output` or `--in-place`. Files with `.min.`
in the name, hidden folders and `node_modules` are skipped in a folder. `-q`
hides the sizes. Exit code: 0 on success, 1 if a file failed, 2 for a usage
error.

## Rules that differ from other minifiers

- **No renaming, no rewriting.** korpress only removes bytes the browser does
  not need. Variable names, property names and the code stay as written. If
  you need mangling or dead-code removal, use a bundler.
- **Errors carry a position.** `minify_js` raises `KorpressError` (a
  `ValueError`) for an unterminated string, template, regular expression or
  block comment. It has `.line` and `.column`, both 1-based, and nothing is
  returned. HTML and CSS never raise today: bad CSS passes through, and an
  inline script that cannot be minified is left as it is.

```python
from korpress import KorpressError, minify_js

try:
    minify_js('var a = "oops;')
except KorpressError as err:
    assert (err.line, err.column) == (1, 9)
```

- **Inline code is handled.** `minify_html` also minifies `<style>` blocks,
  `<script>` blocks and `style=""` attributes. Turn it off with
  `minify_css=False` or `minify_js=False`. It keeps `<pre>`, `<textarea>`,
  conditional comments and scripts of unknown type as they are.
- **License comments stay.** `/*! ... */` is kept by default; pass
  `keep_important_comments=False` (CLI: `--strip-license`) to drop it.
- **Use it at build time, not per request.** Minify once when you build or
  deploy and serve the files. Do not call it in a request handler.
- **Pair it with Korvex.** From Korvex 1.0.0rc9, use its own command:
  `pip install --pre "korvex[minify,brotli]"`, then
  `korvex build static --out dist/static` (or `--in-place`), which minifies
  with korpress and writes `.gz` and `.br` files. Serve the result with
  `app.static("/static", "dist/static", precompressed=True)`. Never run it on
  a templates folder, and do not keep your own `X.gz` or `X.br` next to a
  file `X`: those names are reserved. Nothing is minified or compressed
  while serving.

## Common mistakes

- Minifying inside a handler or on every page render: do it in the build.
- Expecting short names or tree shaking: korpress does neither.
- Passing a `bytes` or a path to `minify_html`, `minify_css` or `minify_js`:
  they take source text. Use `minify_file` for a path.
- Minifying a file that is already `app.min.js`: the CLI skips it in a
  folder, but `minify_file` does not.
- Passing an unknown `kind`, or a file extension korpress cannot guess,
  without `kind=` (or `--type`): it raises `ValueError`.
- Overwriting your source files by mistake: write to a separate `dist/`
  folder (`-o dist/`) and keep `--in-place` for build output only.
- Catching only `KorpressError` for a file read: a file that is not UTF-8
  raises `UnicodeDecodeError`.
