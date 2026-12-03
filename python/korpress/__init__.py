"""korpress: a fast HTML, CSS and JS minifier, written in Rust.

>>> import korpress
>>> korpress.minify_css("a { color : red ; }")
'a{color:red}'
"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any, Literal, Optional, Union

from ._korpress import (
    KorpressError,
    __version__,
    minify_css,
    minify_html,
    minify_js,
)

__all__ = [
    "KorpressError",
    "__version__",
    "kind_of",
    "minify",
    "minify_css",
    "minify_file",
    "minify_html",
    "minify_js",
]

Kind = Literal["html", "css", "js"]
PathLike = Union[str, "os.PathLike[str]"]

_EXTENSIONS: "dict[str, Kind]" = {
    ".html": "html",
    ".htm": "html",
    ".css": "css",
    ".js": "js",
    ".mjs": "js",
    ".cjs": "js",
}

_FUNCTIONS = {"html": minify_html, "css": minify_css, "js": minify_js}


def kind_of(path: PathLike) -> Optional[Kind]:
    """Returns ``"html"``, ``"css"`` or ``"js"`` from a file name, or ``None``."""
    return _EXTENSIONS.get(Path(path).suffix.lower())


def minify(src: str, kind: Kind, **options: Any) -> str:
    """Minifies ``src`` as ``kind`` (``"html"``, ``"css"`` or ``"js"``).

    Keyword options are those of :func:`minify_html`, :func:`minify_css` and
    :func:`minify_js`.
    """
    try:
        func = _FUNCTIONS[kind]
    except KeyError:
        raise ValueError(f"unknown kind {kind!r}, expected 'html', 'css' or 'js'") from None
    return func(src, **options)


def minify_file(
    path: PathLike,
    out: Optional[PathLike] = None,
    *,
    kind: Optional[Kind] = None,
    **options: Any,
) -> "tuple[int, int]":
    """Minifies a file (UTF-8) and writes the result to ``out``.

    ``out`` defaults to the file itself. The kind comes from the extension
    unless given. Returns ``(size_before, size_after)`` in bytes. The output is
    written to a temporary file first, so a failure never truncates anything.
    """
    src_path = Path(path)
    kind = kind or kind_of(src_path)
    if kind is None:
        raise ValueError(f"cannot guess the type of {src_path}, pass kind=")
    raw = src_path.read_bytes()
    result = minify(raw.decode("utf-8-sig"), kind, **options)
    data = result.encode("utf-8")
    dest = Path(out) if out is not None else src_path
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".korpress-tmp")
    try:
        tmp.write_bytes(data)
        os.replace(tmp, dest)
    finally:
        if tmp.exists():
            tmp.unlink()
    return len(raw), len(data)
