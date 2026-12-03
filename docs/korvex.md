# With Korvex

[Korvex](https://github.com/3d3n-pyc/korvex) is a Python web framework that can serve a folder of static files. This page shows how to make that folder as small as possible, with korpress and the standard library.

The order matters:

1. **Minify** the files once, when you build. korpress does this, not the server.
2. **Compress** the minified files (gzip, and brotli if you want it), once.
3. **Serve** the compressed copies. Korvex sends them as they are, so no work is done per request.

Doing the work at build time is the point. Minifying or compressing on every request costs CPU each time and gives you a worse compression level, because the server has to be fast. At build time you can use the highest levels and take your time.

## The build script

Save this as `build_static.py`. It reads the folder `static/` and writes the finished files into `build/static/`. Your sources stay untouched.

```python
"""Minify, then compress, the static folder of a Korvex app."""

import gzip
import shutil
import sys
from pathlib import Path

import korpress

try:
    import brotli  # optional: only used when it is installed
except ImportError:
    brotli = None

COMPRESS = {".html", ".css", ".js", ".mjs", ".svg", ".json", ".txt"}


def build(src: Path, dst: Path) -> None:
    shutil.rmtree(dst, ignore_errors=True)
    for path in sorted(p for p in src.rglob("*") if p.is_file()):
        out = dst / path.relative_to(src)
        out.parent.mkdir(parents=True, exist_ok=True)

        # 1. Minify (HTML, CSS and JS); copy everything else, and files
        #    that are already minified, as they are.
        if korpress.kind_of(path) and ".min." not in path.name:
            korpress.minify_file(path, out)
        else:
            shutil.copyfile(path, out)

        # 2. Compress next to the result, after it is written: Korvex ignores
        #    a compressed file that is older than the original.
        if out.suffix.lower() in COMPRESS:
            data = out.read_bytes()
            write_if_smaller(out.with_name(out.name + ".gz"), gzip.compress(data, 9, mtime=0), data)
            if brotli:
                write_if_smaller(out.with_name(out.name + ".br"), brotli.compress(data, quality=11), data)


def write_if_smaller(target: Path, packed: bytes, data: bytes) -> None:
    if len(packed) < len(data):
        target.write_bytes(packed)


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]))
```

Run it with `python build_static.py static build/static`.

- [`kind_of`](reference/korpress.md) tells which files korpress can minify, from the extension: `.html`, `.css` and `.js` (also `.htm`, `.mjs`, `.cjs`). Images, fonts and the like are copied.
- [`minify_file(path, out)`](reference/korpress.md) reads `path`, writes the result to `out` and returns the size before and after, in bytes. A JavaScript file that korpress cannot minify (an unterminated string, for example) raises `korpress.KorpressError`, so the build stops instead of shipping a broken file. See [Limits and safety](limits.md).
- Files with `.min.` in the name are copied as they are. The [command line](cli.md) does the same when it walks a folder with `--copy`.
- `gzip` is in the standard library. **brotli is optional**: the script uses it only if the `brotli` package is installed (`pip install brotli`), and works without it. Brotli files are a little smaller than gzip files.
- `write_if_smaller` skips a compressed copy that is not smaller than the original, which happens with very small files.
- `mtime=0` makes the gzip output the same on every run, so your build gives identical bytes for identical input.

You can do step 1 from the shell instead, with the [command line](cli.md): `korpress static -o build/static --copy`. You then need a separate loop for step 2.

## Serve the result

```python
from korvex import App

app = App()
app.static("/static", "build/static", precompressed=True)
```

The arguments are the URL prefix, the directory, and `precompressed=True`. For `GET /static/css/app.css`, Korvex looks for `app.css.br` or `app.css.gz` (and `.zst`) next to the file, and sends the one the browser accepts in `Accept-Encoding`. The response keeps the type of the original file (`text/css`), and has `Content-Encoding` and `Vary: Accept-Encoding`. Korvex never creates these files itself. See [Precompressed files](https://github.com/3d3n-pyc/korvex/blob/main/docs/routes.md#precompressed-files) in the Korvex guide for the full rules.

A compressed file that is older than the original is ignored. This is why the script writes the compressed copy after the minified file. If you minify again later, compress again too.

See [precompression](glossary.md#precompression) and [gzip and brotli](glossary.md#gzip-and-brotli) in the glossary.

## Real numbers

The script was run on a copy of the static folder of Korvex's taskboard example: one HTML page, one stylesheet, one SVG icon and eleven JavaScript files, 78,309 bytes in total. brotli was not installed, so only gzip was made.

| File | Original | Minified | Minified + gzip |
| --- | ---: | ---: | ---: |
| `css/app.css` | 21,178 | 17,411 | 4,560 |
| `index.html` | 6,658 | 5,960 | 2,036 |
| `js/store.js` | 9,015 | 6,292 | 2,092 |
| `js/ui/tasks.js` | 11,620 | 8,966 | 3,429 |
| all 15 files | 78,309 | 60,832 | 21,699 |

In bytes, over the whole folder:

- Minifying alone saves 22%: 78,309 down to 60,832.
- Minifying then gzip saves 72%: 78,309 down to 21,699.
- Gzip alone, without minifying, gives 26,176. Minifying first makes the gzip output about 17% smaller.

Gzip does most of the work, as it removes repetition. Minifying adds the part that gzip cannot do, which is removing bytes that carry no meaning. These numbers come from one folder, so yours will differ.

A request to `/static/css/app.css` with `Accept-Encoding: gzip`, through `korvex.testing.TestClient`, returned status 200, `Content-Encoding: gzip`, `Content-Type: text/css` and a body of 4,560 bytes.

## Notes

- The `build/` folder is output. Keep it out of version control and make it part of your deploy.
- korpress does not change the meaning of your code, and it does not rename anything. That also means it does not bundle files together: each file is minified on its own.
