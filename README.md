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
  <a href="#example">Example</a> ·
  <a href="#with-korvex">With Korvex</a> ·
  <a href="#docs">Docs</a> ·
  <a href="#build-and-test">Build and test</a>
</p>

</div>

korpress removes comments and whitespace and makes safe rewrites. It has no
dependency.

Alpha: the API may change before 1.0. Python 3.10 and later, free-threaded
3.14t included.

## Install

```sh
pip install --pre korpress
```

Documentation: https://3d3n-pyc.github.io/korpress/

## Example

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

## What it never changes

korpress never renames a variable, never removes code and never rewrites what
your code means. JS is not parsed into a tree, so the result is about what you
get from removing comments and whitespace, not what terser or esbuild give.
Line breaks that automatic semicolon insertion needs are kept, and `<pre>`,
`<textarea>` and conditional comments are left alone. The limits are listed in
[Limits and safety](https://3d3n-pyc.github.io/korpress/limits/).

## With Korvex

[Korvex](https://github.com/3d3n-pyc/korvex) can serve a folder of static
files, and since 1.0.0rc9 its `korvex build` command minifies that folder with
korpress and compresses it (`pip install --pre "korvex[minify,brotli]"`, then
`korvex build static --out dist/static`). Korvex serves the small files with
`precompressed=True`. See [With Korvex](https://3d3n-pyc.github.io/korpress/korvex/).

## Docs

Start with the [tutorial](https://3d3n-pyc.github.io/korpress/tutorial/): it
minifies a small site step by step. The
[command line](https://3d3n-pyc.github.io/korpress/cli/) page lists every
option. For AI assistants, see
[the AI page](https://3d3n-pyc.github.io/korpress/ai/), with `llms.txt`.

## Build and test

```sh
uv sync
uv run maturin develop --release   # builds and installs the extension
uv run pytest                      # Python tests
cargo test                         # Rust tests, no Python needed
```

Contributor rules are in [AGENTS.md](AGENTS.md). Changes are listed in
[CHANGELOG.md](CHANGELOG.md).

## License

MIT
