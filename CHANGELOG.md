# Changelog

## 0.1.0 (unreleased)

First version.

- CSS minifier: comments, whitespace, empty rules, `;` before `}`, numbers
  (`0.50` -> `.5`, `0px` -> `0`), hex colors, unquoted `url()`, native nesting,
  custom properties left alone.
- JS minifier (token based, no renaming): comments, whitespace, ASI-safe line
  breaks, regex/division and template literals handled, license comments kept.
- HTML minifier: whitespace collapsed like a browser does, comments, attribute
  quotes, boolean attributes, inline `<style>`, `<script>` and `style=""`,
  JSON scripts, `<pre>` / `<textarea>` / svg text left alone.
- Python API (`minify_html`, `minify_css`, `minify_js`, `minify`, `minify_file`)
  and a `korpress` command line.
