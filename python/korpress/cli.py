"""Command line interface: ``korpress FILE_OR_DIR... [-o OUT]``."""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path
from typing import Iterator, List, Optional, Sequence

from . import KorpressError, __version__, kind_of, minify, minify_file

_SKIP_DIRS = {"node_modules", "__pycache__"}


def _parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="korpress",
        description="Minify HTML, CSS and JS files.",
        epilog="With no PATH, reads stdin (needs --type) and writes stdout.",
    )
    p.add_argument("paths", nargs="*", metavar="PATH", help="files or directories")
    p.add_argument("-o", "--output", metavar="OUT", help="output file or directory")
    p.add_argument("-i", "--in-place", action="store_true", help="overwrite the input files")
    p.add_argument("-t", "--type", choices=["html", "css", "js"], help="force the type (needed for stdin)")
    p.add_argument("--copy", action="store_true", help="copy the other files of a directory to --output")
    p.add_argument("--no-css", action="store_true", help="HTML: leave <style> and style='' alone")
    p.add_argument("--no-js", action="store_true", help="HTML: leave <script> alone")
    p.add_argument("--keep-comments", action="store_true", help="HTML: keep comments")
    p.add_argument("--strip-license", action="store_true", help="CSS/JS: drop /*! ... */ comments")
    p.add_argument("-q", "--quiet", action="store_true", help="no statistics")
    p.add_argument("--version", action="version", version=f"korpress {__version__}")
    return p


def _options(args: argparse.Namespace, kind: str) -> dict:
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
    for p in sorted(root.rglob("*")):
        rel = p.relative_to(root).parts[:-1]
        if any(part.startswith(".") or part in _SKIP_DIRS for part in rel):
            continue
        if p.is_file():
            yield p


def _is_min(path: Path) -> bool:
    return ".min." in path.name


def _fmt(before: int, after: int) -> str:
    pct = 100 * (1 - after / before) if before else 0.0
    return f"{before:,} -> {after:,} B ({-pct:+.1f}%)".replace(",", " ")


def main(argv: Optional[Sequence[str]] = None) -> int:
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
    to_stdout = out is None and not args.in_place

    jobs: List[tuple] = []  # (source, destination or None, kind or None, copy)
    for p in inputs:
        if p.is_dir():
            if out is not None and out.resolve() == p.resolve():
                parser.error("--output cannot be the input directory (use --in-place)")
            for f in _walk(p):
                dest = (out / f.relative_to(p)) if out else f
                k = None if _is_min(f) else (args.type or kind_of(f))
                jobs.append((f, dest, k, out is not None and args.copy))
        else:
            if out is not None:
                dest = out / p.name if (out.is_dir() or str(args.output).endswith(("/", "\\"))) else out
            else:
                dest = p if args.in_place else None
            k = args.type or kind_of(p)
            if k is None:
                parser.error(f"cannot guess the type of {p}, use --type")
            jobs.append((p, dest, k, False))

    failures = total_before = total_after = done = 0
    for src, dest, kind, copy in jobs:
        if kind is None:
            if copy and dest is not None:
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, dest)
            continue
        try:
            if dest is None:
                text = src.read_bytes().decode("utf-8-sig")
                result = minify(text, kind, **_options(args, kind))
                sys.stdout.write(result)
                before, after = len(text.encode("utf-8")), len(result.encode("utf-8"))
            else:
                before, after = minify_file(src, dest, kind=kind, **_options(args, kind))
        except (KorpressError, UnicodeDecodeError) as e:
            failures += 1
            print(f"korpress: {src}: {e}", file=sys.stderr)
            continue
        done += 1
        total_before += before
        total_after += after
        if not args.quiet and not to_stdout:
            print(f"{src}: {_fmt(before, after)}", file=sys.stderr)
    if not args.quiet and done > 1:
        print(f"total: {done} files, {_fmt(total_before, total_after)}", file=sys.stderr)
    return 1 if failures else 0


def _stdin(parser: argparse.ArgumentParser, args: argparse.Namespace) -> int:
    if not args.type:
        parser.error("reading stdin needs --type html|css|js")
    text = sys.stdin.buffer.read().decode("utf-8-sig")
    try:
        result = minify(text, args.type, **_options(args, args.type))
    except KorpressError as e:
        print(f"korpress: <stdin>: {e}", file=sys.stderr)
        return 1
    if args.output:
        Path(args.output).write_text(result, encoding="utf-8")
    else:
        sys.stdout.write(result)
    return 0


if __name__ == "__main__":
    sys.exit(main())
