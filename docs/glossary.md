# Glossary

Short meanings for the words the guide uses. Each one ends with where korpress covers it.

## abi3

Python extensions written in a compiled language are usually built once for each Python version. An abi3 build uses a stable subset of Python's C interface, so one file works on every Python from a minimum version onward.

In korpress: the regular wheels are built as abi3 for Python 3.10 and later, so one wheel covers 3.10 to 3.14. The free-threaded build needs its own wheel, see [free-threaded](#free-threaded). See [Rust](rust.md) for the crate behind it.

## ASI

Short for automatic semicolon insertion. JavaScript lets you leave out some semicolons, and the language puts them back where a line break makes a statement end. This means a line break can matter, so a minifier cannot always join two lines.

In korpress: the JavaScript minifier keeps the line breaks that ASI needs and drops the others. When it is unsure, it keeps the break. See [JavaScript](js.md).

## Free-threaded

A Python build, available from 3.13 and written `3.14t` for 3.14, that runs without the global interpreter lock. Several threads can then run Python code at the same time. Compiled extensions have to be built for it.

In korpress: the tests run on 3.14t in CI, and the release builds separate wheels for it, because the abi3 wheels do not cover it. See [abi3](#abi3).

## gzip and brotli

Two ways to compress a file for the web. A browser says which ones it understands in the `Accept-Encoding` header. gzip is understood everywhere and is in the Python standard library. brotli makes smaller files, but needs the `brotli` package in Python.

In korpress: korpress does not compress anything. The build script in [With Korvex](korvex.md) uses `gzip`, and `brotli` only if it is installed. See [precompression](#precompression).

## Inline script and style

JavaScript and CSS written inside an HTML page, in a `<script>` or `<style>` element, or in a `style=""` attribute, instead of in a separate file.

In korpress: the HTML minifier passes them to the JavaScript and CSS minifiers. `minify_css=False` and `minify_js=False` turn this off. See [HTML](html.md).

## Minifier

A tool that makes a file smaller without changing what it does. It removes comments, spaces and line breaks that the reader of the file, a browser here, does not need.

In korpress: three minifiers, for HTML, CSS and JavaScript. korpress does not rename variables or rewrite your logic. See [What is korpress](index.md) and [Limits and safety](limits.md).

## Precompression

Compressing a file once, ahead of time, and saving the result next to the original (`app.css` and `app.css.gz`), instead of compressing it on every request. The server only has to pick the right file. The highest compression level can be used, because the time does not matter.

In korpress: the build script in [With Korvex](korvex.md) minifies, then compresses, and Korvex serves the result with `precompressed=True`.

## Regex and division ambiguity

In JavaScript, the character `/` can start a regular expression (`/ab+c/`) or be a division (`a / b`). Which one it is depends on what comes before it, and a wrong guess can cut a file in the wrong place.

In korpress: the JavaScript minifier decides from the previous significant token, and from a small record of what each `(` and `{` belonged to. See [JavaScript](js.md).

## Template literal

A JavaScript string written between backticks. It can span several lines and hold `${...}` expressions, and spaces and line breaks inside it are part of the value.

In korpress: the content of a template literal is copied as it is, `${...}` included. An unterminated one is an error. See [JavaScript](js.md) and [The error type](rust.md#the-error-type).

## Whitespace collapsing

Replacing a run of spaces, tabs and line breaks with one space, or with nothing when the browser would not show it anyway, as next to a block tag like `<div>`. It is not done inside `<pre>` and `<textarea>`, where whitespace is shown.

In korpress: this is what the HTML minifier does to text, and the CSS minifier does the same around selectors and values. `collapse_whitespace` turns it off in HTML. See [HTML](html.md) and [CSS](css.md).
