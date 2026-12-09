# Working on korpress

Instructions for AI coding agents working on this repository. To use
korpress in a project, read `.agents/skills/korpress/SKILL.md`.

korpress is an HTML, CSS and JS minifier written in Rust, with a Python
bridge built with PyO3 and maturin. Read the file-by-file layout in
[CONTRIBUTING.md](CONTRIBUTING.md) before changing anything.

## Setup and checks

```sh
uv sync                              # Python, the tools, and korpress built from source
uv run maturin develop --release     # after changing Rust code, before running Python
```

Before saying a change is done, run what CI runs:

```sh
cargo fmt && cargo clippy --all-targets --features python -- -D warnings && cargo test
uv run ruff check . && uv run ruff format .
uv run pyright
uv run pytest
uv run --group docs zensical build --strict --clean   # if docs or docstrings changed
```

`tests/test_node.py` needs Node.js and is skipped without it. CI has it, so
install it before saying a JS change is done.

## Rules

- **Python 3.10 to 3.15, and free-threaded 3.14t and 3.15t.** CI also runs the tests on
  3.14t and 3.15t with `-W error::RuntimeWarning`.
- **The output must never change meaning.** A minifier bug breaks a user's
  site. When a rule is unsure, leave the input as it is. Every new rule needs
  a test, and a JS rule also needs a differential test in `tests/test_node.py`
  (run the original and the minified script in node, compare what they print).
- **No performance regression.** The three minifiers are one pass over the
  input: no extra copy, allocation or second pass without measuring it.
- **Rust**: only `python.rs` uses PyO3 (behind the `python` feature). `css.rs`,
  `html.rs`, `js.rs` and `error.rs` stay plain Rust, so `cargo test` and Rust
  users need no Python. No dependency for parsing.
- **Docstrings are documentation**: the site's reference pages are built from
  the Python docstrings and `_korpress.pyi`. Write them for users, in plain
  English.
- **Keep the docs in step**: the guide in `docs/`, the README when a headline
  changes, and the skill when something it shows changes. The skill has two
  copies that must stay identical: `.agents/skills/korpress/SKILL.md` and
  `python/korpress/_skill/SKILL.md` (check with `cmp`).
- **Before 1.0, break the API directly**: no deprecation shims. Every change
  goes in `CHANGELOG.md` under `## Unreleased`, with how to update.
- Code, comments, docs and commit messages are in English. Commits follow
  Conventional Commits (`feat:`, `fix:`, `docs:`, `perf:`...).
