# korpress

A fast HTML, CSS and JS minifier for Python, written in Rust.

```sh
pip install korpress
```

> Alpha. The three minifiers are written by hand (no parser dependency), and
> checked against thousands of real files, but there are limits, see
> [What it does not do](#what-it-does-not-do).

## Use it

```python
import korpress

korpress.minify_css("a { color : red ; margin : 0px }")      # 'a{color:red;margin:0}'
korpress.minify_js("var a = 1 ; // hi\nvar b = a + 1")         # 'var a=1;var b=a+1'
korpress.minify_html("<div>\n  <p> Hello  <b>you</b> </p>\n</div>")
# '<div><p>Hello <b>you</b></p></div>'

korpress.minify(source, "css")                  # same, kind chosen at runtime
korpress.minify_file("app.css", "app.min.css")  # returns (bytes_before, bytes_after)
```

JS can fail on broken input (unterminated string, comment, template or regular
expression). It raises `korpress.KorpressError`, a `ValueError` with `.line` and
`.column`. CSS and HTML never raise: they minify what they understand and leave
the rest alone.

### Command line

```sh
korpress app.js                       # to stdout
korpress site/ -o dist/               # a whole tree, with statistics
korpress site/ -o dist/ --copy        # ... and copy the other files (images, ...)
korpress page.html -i                 # in place
cat a.css | korpress -t css           # stdin
```

Files named `*.min.*`, hidden directories and `node_modules` are skipped.

### Options

| Function | Keyword options |
|---|---|
| `minify_html` | `collapse_whitespace=True`, `remove_comments=True`, `minify_css=True`, `minify_js=True` |
| `minify_css` | `keep_important_comments=True` (`/*! ... */`) |
| `minify_js` | `keep_important_comments=True` (`/*! ... */`, `@license`, `@preserve`), `drop_final_semicolon=False` |

## From Rust

The core has no dependency and no Python:

```rust
let css = _korpress::css::minify("a { color : red }");
let js = _korpress::js::minify("var a = 1;")?;           // Result<String, Error>
let html = _korpress::html::minify("<p> a </p>", &Default::default());
```

## What it does

**CSS**: comments, whitespace, empty rules, the last `;`, `0.50` to `.5`,
`0px` to `0` (not where it would break: `calc()`, `var()` fallbacks, `flex`),
`#ffffff` to `#fff`, quotes in `url()`, `!important`. Selectors keep their
descendant combinators (`a :hover` is not `a:hover`). Custom properties and
native nesting are supported.

**JS**: comments, whitespace, useless `;` before `}`. Line breaks that
automatic semicolon insertion needs are kept: `return⏎x`, `a⏎++b`,
`let a⏎[b] = c`, `() => {}⏎[1, 2].map(f)`. Regular expressions are told apart
from divisions, including after `)` and `}`, and `${...}` in template literals
is scanned like code.

**HTML**: whitespace collapsed like a browser would (kept between inline
elements, dropped around blocks), comments, quotes around attributes,
`disabled=""` to `disabled`, `class` normalized, redundant
`type="text/javascript"`, inline `<style>`, `<script>`, `style=""` and JSON
scripts minified. `<pre>`, `<textarea>`, svg text and conditional comments are
left alone. A script that cannot be minified is left as it was.

## What it does not do

- **No renaming, no dead code removal, no AST** in JS. The result is about what
  you get from removing comments and whitespace, not from a tool like terser or
  esbuild. On a mix of 15 000 JS files found on a machine (many already
  minified) the total shrank by 22 %.
- No CSS rule merging or shorthand rewriting, no HTML optional-tag omission.
- JS is not parsed: JSX, TypeScript and Flow are not supported.
- Broken HTML is minified, not repaired. Removing whitespace between tags can
  change how a *malformed* document is parsed (an unclosed `<a>` for instance).

## How it was checked

`cargo test` and `pytest` cover the behavior. On top of that,
[`tests/corpus`](tests/corpus) holds differential checks that were run on real
files found on disk:

| | Files | Check | Result |
|---|---|---|---|
| JS | 15 237 (246 MB) | same AST (acorn) before and after | 15 235 identical, 2 do not parse with acorn |
| CSS | 747 | csso gives the same output on the original and on korpress's | 741 identical, 5 differ by `var()` fallback spacing or invalid input |
| HTML | 422 | same DOM and rendered text (parse5) | 412 identical, 10 differ on templates or unclosed tags |

Speed on that JS corpus: 246 MB in about 1.8 s on one core.

## Build

```sh
uv venv && uv pip install maturin pytest
maturin develop --release        # builds and installs the extension
pytest                           # Python tests
cargo test                       # Rust tests, no Python needed
```

## License

MIT
