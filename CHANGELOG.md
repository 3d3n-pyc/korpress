# Changelog

## Unreleased

### Added

- Python 3.15 and free-threaded 3.15t are now supported and tested, with `cp315t` wheels. CI also runs on the 3.16 pre-release, without blocking. Nothing to update.

### Docs

- The documentation site is built with Zensical instead of MkDocs Material: `uv run --group docs zensical build --strict --clean`.

### Security

- `minify_html` no longer joins a text `<` (or `</`) to the text after a removed comment. `<<!-- c -->script>` used to become a real `<script>` tag: the comment is now kept in that one case. Nothing to update.
- `korpress DIR -o OUT` and `korpress DIR --in-place` skip a symlink that points outside `DIR`, for every file, as `--copy` already did. Such a link used to be read into `OUT`, or have its target rewritten in place. Nothing to update; the skipped file is named on stderr.

## 0.1.0a2

### Fixed

- `korpress.__version__` and `korpress --version` give the package's version (such as `0.1.0a2`), not the Rust crate's (`0.1.0`).

### Changed

- The Korvex page, the README and the agent skill recommend `korvex build` (Korvex 1.0.0rc9 or later) to minify and precompress static files for Korvex.

## 0.1.0a1

First alpha: HTML, CSS and JS minifiers, a Python API, a command line and a Rust core.

- CSS minifier: comments, whitespace, empty rules, the last `;`, numbers (`0.50` to `.5`, `0px` to `0`, not inside `calc()`, `var()` fallbacks or `flex`), hex colors, quotes in `url()`, native nesting. Custom properties are left alone.
- JS minifier, token based, with no renaming and no dead code removal: comments, whitespace and useless `;` before `}`. Line breaks that automatic semicolon insertion needs are kept, regular expressions are told apart from divisions, `${...}` in template literals is scanned like code, and `/*!`, `@license` and `@preserve` comments are kept. Broken input (an unterminated string, comment, template or regular expression) raises `korpress.KorpressError`, a `ValueError` with `.line` and `.column`.
- HTML minifier: whitespace collapsed like a browser does, comments, attribute quotes, boolean attributes, redundant `type="text/javascript"`, and inline `<style>`, `<script>`, `style=""` and JSON scripts. `<pre>`, `<textarea>`, svg text and conditional comments are left alone. A script that cannot be minified is left as it was.
- Python API: `minify_html`, `minify_css`, `minify_js`, `minify` and `minify_file`, with keyword options such as `keep_important_comments` and `collapse_whitespace`.
- `korpress` command line: a file, a whole tree with `-o`, `--copy` for the other files, `-i` for in place, and `-t` for standard input. Files named `*.min.*`, hidden directories and `node_modules` are skipped.
- Rust core with no Python and no dependency: `_korpress::css`, `_korpress::js` and `_korpress::html`.
- Python 3.10 or later. Wheels for Linux, macOS, Windows and free-threaded 3.14t.
- Documentation site (MkDocs): tutorial, guide, command line, Korvex page, glossary, API reference and an AI page with `llms.txt`.
