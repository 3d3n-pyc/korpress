"""The ``korpress`` command line tool.

Run ``korpress --help`` for usage. The entry point is :func:`main`.
"""

from __future__ import annotations

import argparse
import shutil
import sys
from collections.abc import Iterator, Sequence
from pathlib import Path

from . import Kind, KorpressError, __version__, kind_of, minify, minify_file

_SKIP_DIRS = {"node_modules", "__pycache__"}


_DESCRIPTION = """\
Make HTML, CSS and JavaScript files smaller.

korpress removes spaces, comments and other bytes the browser does not need.
The type of each file comes from its extension (.html, .css, .js). Files with
.min. in their name (like app.min.js) are skipped when found in a folder.
Giving one file prints the result on screen. Giving several files or a folder
needs --output or --in-place. Sizes are printed on stderr unless you use -q.
"""

_EPILOG = """\
examples:
  korpress style.css                    print the minified file on screen
  korpress style.css -o style.min.css   write the result to a new file
  korpress page.html --in-place         overwrite page.html
  korpress src/ -o dist/ --copy         minify a folder into dist/, and copy
                                        the other files (images...) as is
  cat app.js | korpress -t js           read stdin, write stdout

exit code: 0 on success, 1 if a file failed to minify, 2 for a usage error.
"""


def _parser() -> argparse.ArgumentParser:
    """Builds the argument parser, with its help text and all the options."""
    p = argparse.ArgumentParser(
        prog="korpress",
        description=_DESCRIPTION,
        epilog=_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    p.add_argument("paths", nargs="*", metavar="PATH", help="files or folders to minify; with none, read stdin")
    p.add_argument("-o", "--output", metavar="OUT", help="where to write: a file, or a folder for several inputs")
    p.add_argument("-i", "--in-place", action="store_true", help="overwrite the input files with the minified result")
    p.add_argument(
        "-t",
        "--type",
        choices=["html", "css", "js"],
        help="force the type instead of guessing it from the extension (required for stdin)",
    )
    p.add_argument(
        "--copy",
        action="store_true",
        help="with a folder and --output, also copy the files that are not minified (images...)",
    )
    p.add_argument("--no-css", action="store_true", help='HTML: do not minify <style> blocks and style="" attributes')
    p.add_argument("--no-js", action="store_true", help="HTML: do not minify <script> blocks")
    p.add_argument("--keep-comments", action="store_true", help="HTML: keep <!-- comments -->")
    p.add_argument(
        "--strip-license", action="store_true", help="CSS/JS: also drop /*! ... */ license comments (kept by default)"
    )
    p.add_argument("-q", "--quiet", action="store_true", help="do not print file sizes")
    p.add_argument("--version", action="version", version=f"korpress {__version__}", help="show the version and exit")
    return p


def _options(args: argparse.Namespace, kind: str) -> dict:
    """Turns the command line flags into the keyword options for one kind of file."""
    if kind == "html":
        return {
            "minify_css": not args.no_css,
            "minify_js": not args.no_js,
            "remove_comments": not args.keep_comments,
        }
    if args.strip_license:
        return {"keep_important_comments": False}
    return {}


def _walk(root: Path) -> Iterator[Path]:
    """Yields every file under ``root`` in sorted order, skipping hidden and dependency folders."""
    for p in sorted(root.rglob("*")):
        rel = p.relative_to(root).parts[:-1]
        if any(part.startswith(".") or part in _SKIP_DIRS for part in rel):
            continue
        if p.is_file():
            yield p


def _escapes(path: Path, root: Path) -> bool:
    """Tells whether ``path`` is a symlink pointing outside the folder ``root``."""
    return path.is_symlink() and not path.resolve().is_relative_to(root.resolve())


def _is_min(path: Path) -> bool:
    """Tells whether the file name has ``.min.`` in it, meaning it is already minified."""
    return ".min." in path.name


def _fmt(before: int, after: int) -> str:
    """Formats a size change like ``1 000 -> 800 B (-20.0%)``."""
    pct = 100 * (1 - after / before) if before else 0.0
    return f"{before:,} -> {after:,} B ({-pct:+.1f}%)".replace(",", " ")


def _why(e: Exception) -> str:
    """Gives a short one-line reason for an error."""
    if isinstance(e, OSError) and e.strerror:
        return e.strerror
    return str(e).replace("\n", " ")


def _copy_plain(src: Path, dest: Path, root: Path) -> None:
    """Copies a non-minified file, skipping symlinks that leave the input folder."""
    if _escapes(src, root):
        print(f"korpress: {src}: skipped, symlink points outside {root}", file=sys.stderr)
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest)


def _one(args: argparse.Namespace, src: Path, dest: Path | None, kind: Kind) -> tuple[int, int]:
    """Minifies one file to ``dest`` (or stdout when ``dest`` is None) and returns its sizes."""
    if dest is not None:
        return minify_file(src, dest, kind=kind, **_options(args, kind))
    text = src.read_bytes().decode("utf-8-sig")
    result = minify(text, kind, **_options(args, kind))
    sys.stdout.write(result)
    return len(text.encode("utf-8")), len(result.encode("utf-8"))


def main(argv: Sequence[str] | None = None) -> int:
    """Runs the command line tool and returns the exit code.

    ``argv`` is the list of arguments (without the program name). It defaults
    to ``sys.argv[1:]``. Returns 0 on success and 1 if any file failed. Wrong
    usage exits with code 2 and a message."""
    parser = _parser()
    args = parser.parse_args(argv)

    if not args.paths:
        return _stdin(parser, args)

    if args.in_place and args.output:
        parser.error("--in-place and --output are exclusive")
    inputs = [Path(p) for p in args.paths]
    for p in inputs:
        if not p.exists():
            parser.error(f"no such file or directory: {p}")
    has_dir = any(p.is_dir() for p in inputs)
    out = Path(args.output) if args.output else None
    if len(inputs) > 1 or has_dir:
        if not (out or args.in_place):
            parser.error("several files or a directory need --output or --in-place")
        if out and out.exists() and not out.is_dir():
            parser.error("--output must be a directory here")

    jobs: list[tuple] = []  # (source, destination or None, kind or None, copy, root)
    for p in inputs:
        if p.is_dir():
            if out is not None and out.resolve() == p.resolve():
                parser.error("--output cannot be the input directory (use --in-place)")
            for f in _walk(p):
                dest = (out / f.relative_to(p)) if out else f
                k = None if _is_min(f) else (args.type or kind_of(f))
                jobs.append((f, dest, k, out is not None and args.copy, p))
        else:
            if out is not None:
                dest = out / p.name if (out.is_dir() or str(args.output).endswith(("/", "\\"))) else out
            else:
                dest = p if args.in_place else None
            k = args.type or kind_of(p)
            if k is None:
                parser.error(f"cannot guess the type of {p}, use --type")
            jobs.append((p, dest, k, False, None))

    failures = total_before = total_after = done = 0
    for src, dest, kind, copy, root in jobs:
        try:
            if kind is None:
                if copy and dest is not None:
                    _copy_plain(src, dest, root)
                continue
            before, after = _one(args, src, dest, kind)
        except (KorpressError, OSError, UnicodeDecodeError) as e:
            failures += 1
            print(f"korpress: {src}: {_why(e)}", file=sys.stderr)
            continue
        done += 1
        total_before += before
        total_after += after
        if not args.quiet and dest is not None:
            print(f"{src}: {_fmt(before, after)}", file=sys.stderr)
    if not args.quiet and done > 1:
        print(f"total: {done} files, {_fmt(total_before, total_after)}", file=sys.stderr)
    return 1 if failures else 0


def _stdin(parser: argparse.ArgumentParser, args: argparse.Namespace) -> int:
    """Minifies text read from stdin and writes it to ``--output`` or stdout."""
    if not args.type:
        parser.error("reading stdin needs --type html|css|js")
    try:
        text = sys.stdin.buffer.read().decode("utf-8-sig")
        result = minify(text, args.type, **_options(args, args.type))
        if args.output:
            Path(args.output).write_text(result, encoding="utf-8")
    except (KorpressError, OSError, UnicodeDecodeError) as e:
        print(f"korpress: <stdin>: {_why(e)}", file=sys.stderr)
        return 1
    if not args.output:
        sys.stdout.write(result)
    return 0


if __name__ == "__main__":
    sys.exit(main())
