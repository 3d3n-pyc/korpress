# Corpus checks

`cargo test` and `pytest` cover the behavior. These scripts check something
else: that korpress does not change the meaning of **real** files. Point them at
any folder of `.js`, `.css` and `.html` files.

```sh
cd tests/corpus && npm install
cargo build --release --example min
# minify every file next to itself (FILE -> FILE.min)
../../target/release/examples/min path/to/*.js
ls path/to/*.js > list.txt

node js_ast.js   list.txt   # same AST before/after (acorn); empty statements ignored
node css_diff.js list.txt   # csso gives the same result on the original and on our output
node html_dom.js list.txt   # same DOM (parse5) and same rendered text
```

Known, accepted differences: `var(--x, 1)` fallbacks lose the space after the
comma, invalid input (templates, unclosed tags) can parse differently once the
whitespace between tags is gone.
