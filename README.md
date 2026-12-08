<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/3d3n-pyc/korpress/main/docs/assets/banner-dark.svg">
  <img alt="korpress" src="https://raw.githubusercontent.com/3d3n-pyc/korpress/main/docs/assets/banner-light.svg" width="380">
</picture>

*A fast HTML, CSS and JS minifier for Python, written in Rust.*

[![PyPI](https://img.shields.io/pypi/v/korpress.svg)](https://pypi.org/project/korpress/)
[![Python versions](https://img.shields.io/pypi/pyversions/korpress.svg)](https://pypi.org/project/korpress/)
[![CI](https://github.com/3d3n-pyc/korpress/actions/workflows/ci.yml/badge.svg)](https://github.com/3d3n-pyc/korpress/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/3d3n-pyc/korpress/blob/main/LICENSE)

<a href="https://www.cybedefend.com/badge"><img src="https://www.cybedefend.com/badge/ship.svg" alt="CybeDefend: SHIP" height="36"></a>

<p>
  <a href="#install">Install</a> ·
  <a href="#why-korpress">Why korpress</a> ·
  <a href="#with-korvex">With Korvex</a> ·
  <a href="#the-guide">Guide</a> ·
  <a href="#contributing">Contributing</a>
</p>

</div>

## Install

```sh
pip install --pre korpress
```

```python
import korpress

print(korpress.minify_css("a { color : red ; margin : 0px }"))
# a{color:red;margin:0}
print(korpress.minify_js("var a = 1 ; // hi\nvar b = a + 1"))
# var a=1;var b=a+1
print(korpress.minify_html("<div>\n  <p> Hello  <b>you</b> </p>\n</div>"))
# <div><p>Hello <b>you</b></p></div>
```

The same from the command line:

```sh
korpress app.js                  # to stdout
korpress site/ -o dist/          # a whole tree, with statistics
```

## Why korpress

korpress removes comments and whitespace and makes safe rewrites.

- **Fast.** The core is written in Rust.
- **Safe.** It never renames a variable, never removes code and never
  rewrites what your code means. JS is not parsed into a tree, so the result
  is about what you get from removing comments and whitespace, not what
  terser or esbuild give. Line breaks that automatic semicolon insertion
  needs are kept, and `<pre>`, `<textarea>` and conditional comments are
  left alone. The limits are listed in
  [Limits and safety](https://3d3n-pyc.github.io/korpress/limits/).
- **No dependency.** HTML, CSS and JS, from Python or from the command line,
  for one string or a whole tree.
- **Free-threaded.** Python 3.14t and 3.15t are supported.

It is in alpha: the API may change before 1.0. Python 3.10 and later.

## With Korvex

[Korvex](https://github.com/3d3n-pyc/korvex) can serve a folder of static
files. Its `korvex build` command minifies that folder with korpress and
compresses it:

```sh
pip install "korvex[minify,brotli]"
korvex build static --out dist/static
```

Korvex serves the small files with `precompressed=True`. See
[With Korvex](https://3d3n-pyc.github.io/korpress/korvex/).

## The guide

The full guide is at https://3d3n-pyc.github.io/korpress/. For AI assistants
there is an `llms.txt`, described on
[the AI page](https://3d3n-pyc.github.io/korpress/ai/).

- [Tutorial](https://3d3n-pyc.github.io/korpress/tutorial/): minify a small
  site step by step.
- [Command line](https://3d3n-pyc.github.io/korpress/cli/): every option of
  the `korpress` command.
- [HTML](https://3d3n-pyc.github.io/korpress/html/): what the HTML minifier
  changes and leaves alone.
- [CSS](https://3d3n-pyc.github.io/korpress/css/): what the CSS minifier
  changes and leaves alone.
- [JavaScript](https://3d3n-pyc.github.io/korpress/js/): what the JS minifier
  changes and leaves alone.
- [Limits and safety](https://3d3n-pyc.github.io/korpress/limits/): what
  korpress does not do, errors and safety limits.
- [With Korvex](https://3d3n-pyc.github.io/korpress/korvex/): minify the
  assets of a Korvex app.
- [From Rust](https://3d3n-pyc.github.io/korpress/rust/): use the Rust core
  without Python.
- [Glossary](https://3d3n-pyc.github.io/korpress/glossary/): plain-words
  definitions of the terms used.
- [For AI assistants](https://3d3n-pyc.github.io/korpress/ai/): `llms.txt`
  and notes for AI assistants.

## Contributing

```sh
uv sync
uv run maturin develop --release   # builds and installs the extension
uv run pytest                      # Python tests
cargo test                         # Rust tests, no Python needed
```

- [AGENTS.md](https://github.com/3d3n-pyc/korpress/blob/main/AGENTS.md):
  contributor rules.
- [CHANGELOG.md](https://github.com/3d3n-pyc/korpress/blob/main/CHANGELOG.md):
  changes by release.

## License

MIT. See [LICENSE](https://github.com/3d3n-pyc/korpress/blob/main/LICENSE).
