# Contributing

## Setup

You need [uv](https://docs.astral.sh/uv/) and a Rust toolchain
([rustup](https://rustup.rs/)). Node.js is needed for `tests/test_node.py`
and the corpus checks.

```sh
git clone https://github.com/3d3n-pyc/korpress
cd korpress
uv sync                                # Python, the tools, and korpress built from source
uv run maturin develop --release       # after changing Rust code
```

## Layout

```
src/
  lib.rs      crate root: declares the modules, re-exports Error and Result
  css.rs      the CSS minifier: items split at top-level { ; }, supports nesting
  html.rs     the HTML minifier: streaming tokenizer, whitespace, attributes;
              hands inline <style>, <script> and style="" to css and js
  js.rs       the JS minifier: token based, no AST, keeps the line breaks ASI needs
  error.rs    Error: message, line and column, for JS that cannot be minified
  python.rs   PyO3 bindings (the korpress._korpress module); only with the
              `python` feature, which maturin turns on
python/korpress/
  __init__.py   what `import korpress` gives: minify, minify_file, kind_of
  cli.py        the `korpress` command (also `python -m korpress`)
  __main__.py   runs cli.main
  _korpress.pyi type stubs for the Rust module (docs and pyright read them)
  py.typed      marks the package as typed
  _skill/       a copy of the agent skill shipped inside the package
examples/
  min.rs        `cargo run --release --example min -- FILE...`, used by the corpus checks
tests/
  test_api.py   the Python functions
  test_cli.py   the command line
  test_node.py  runs original and minified JS in node and compares the output
  corpus/       manual checks on real files (see below)
docs/           the guide, published at https://3d3n-pyc.github.io/korpress/;
                docs/reference/ comes from the docstrings
.agents/skills/korpress/SKILL.md   the skill for agents that use korpress
```

Rust tests live next to the code in `src/`. Only `python.rs` uses PyO3; keep
the other modules plain Rust.

The skill exists twice, in `.agents/skills/korpress/SKILL.md` and
`python/korpress/_skill/SKILL.md`. Edit both and check with
`cmp .agents/skills/korpress/SKILL.md python/korpress/_skill/SKILL.md`.

## Before opening a PR

```sh
cargo fmt && cargo clippy --all-targets --features python -- -D warnings && cargo test
uv run ruff check . && uv run ruff format .
uv run pyright
uv run pytest
```

CI runs the same checks, and the Python tests on 3.10 to 3.15 and on
free-threaded 3.14t and 3.15t. To preview the docs:

```sh
uv run --group docs zensical serve       # http://127.0.0.1:8000, reloads on save
uv run --group docs zensical build --strict --clean
```

CI builds them with `--strict`: a broken link or reference fails the PR.

Python code must run on 3.10. Commit messages follow
[Conventional Commits](https://www.conventionalcommits.org/) (`feat:`,
`fix:`, `docs:`, ...). Every change goes in `CHANGELOG.md` under
`## Unreleased`, with how to update.

## Corpus checks

`cargo test` and `pytest` cover the behavior. The scripts in `tests/corpus/`
check something else: that korpress does not change the meaning of real
files. They are not run by CI. Point them at any folder of `.js`, `.css` and
`.html` files.

```sh
cd tests/corpus && npm install
cargo build --release --example min
# minify every file next to itself (FILE -> FILE.min)
../../target/release/examples/min path/to/*.js
ls path/to/*.js > list.txt

node js_ast.js   list.txt   # same AST before and after (acorn); empty statements ignored
node css_diff.js list.txt   # csso gives the same result on the original and on our output
node html_dom.js list.txt   # same DOM (parse5) and same rendered text
```

`node js_firstdiff.js FILE` (after minifying FILE to FILE.min) prints the first
AST difference in one file. Known, accepted differences: `var(--x, 1)` fallbacks lose the space
after the comma, and invalid input (templates, unclosed tags) can parse
differently once the whitespace between tags is gone. Any other difference is
a bug.

## Adding a minification rule safely

A rule that is wrong breaks a site, so go in this order.

1. Write the test first, with the input a user would hit and the exact output
   you expect. Add the cases where the rule must not fire: strings,
   templates, regular expressions, `<pre>`, comments, `calc()`, custom
   properties. Rust unit tests go next to the code in `src/`; Python-visible
   behavior goes in `tests/test_api.py`.
2. For JS, add a script to `SCRIPTS` in `tests/test_node.py`. It runs the
   original and the minified code in node and compares the output.
3. Write the rule so that, when it is unsure, it leaves the input unchanged.
   For JS line breaks, keep the break rather than drop it.
4. Keep it one pass: no extra copy of the input and no second walk over it.
5. Run the corpus checks above on a real folder of files and compare before
   and after. Real files find what the unit tests did not.
6. Update `docs/` (the page for that language and `limits.md` if a limit
   changes), the skill if it shows the behavior, and `CHANGELOG.md`.

## Releasing

Set the version in `pyproject.toml` and move the `## Unreleased` entries in
`CHANGELOG.md` under it. Then push a tag that matches it:

```sh
git tag v0.1.0a1
git push origin v0.1.0a1
```

The release workflow (`.github/workflows/release.yml`) first checks that the
tag, without its `v`, equals the version in `pyproject.toml`; if not, it
stops. It then builds wheels for Linux (x86_64, aarch64), macOS (Intel and
Apple silicon), Windows and free-threaded 3.14t and 3.15t, plus an sdist. Each one is
installed in a fresh environment and smoke-tested, and the result is
published to PyPI. Run by hand from the Actions tab, it builds and tests
without publishing.

Publishing needs two one-time settings: a `pypi` environment in the GitHub
repo, and a [trusted publisher](https://docs.pypi.org/trusted-publishers/)
on PyPI pointing at `release.yml` and that environment.
