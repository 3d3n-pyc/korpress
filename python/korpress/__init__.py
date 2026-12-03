"""korpress: a fast HTML, CSS and JS minifier, written in Rust.

>>> import korpress
>>> korpress.minify_css("a { color : red ; }")
'a{color:red}'
"""

from __future__ import annotations

import os
import stat
import tempfile
from importlib.metadata import version
from pathlib import Path
from typing import Any, Literal

from ._korpress import (
    KorpressError,
    minify_css,
    minify_html,
    minify_js,
)

__version__: str = version("korpress")
"""The installed version, e.g. ``0.1.0a1`` (from the package metadata, not the Rust crate)."""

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
PathLike = str | os.PathLike[str]

_EXTENSIONS: dict[str, Kind] = {
    ".html": "html",
    ".htm": "html",
    ".css": "css",
    ".js": "js",
    ".mjs": "js",
    ".cjs": "js",
}

_FUNCTIONS = {"html": minify_html, "css": minify_css, "js": minify_js}


def kind_of(path: PathLike) -> Kind | None:
    """Guesses the kind of a file from its extension.

    Returns ``"html"`` (``.html``, ``.htm``), ``"css"`` (``.css``) or ``"js"``
    (``.js``, ``.mjs``, ``.cjs``). The match ignores case. Returns ``None`` for
    any other extension. The file does not need to exist.

    >>> kind_of("site/app.MJS")
    'js'
    >>> kind_of("notes.txt") is None
    True
    """
    return _EXTENSIONS.get(Path(path).suffix.lower())


def minify(src: str, kind: Kind, **options: Any) -> str:
    """Minifies a string of source code and returns the smaller string.

    ``kind`` says what the code is: ``"html"``, ``"css"`` or ``"js"``. Any
    other value raises ``ValueError``. Extra keyword options are passed to
    :func:`minify_html`, :func:`minify_css` or :func:`minify_js`, so see those
    for what each kind accepts. Invalid source raises :class:`KorpressError`.

    >>> minify("a { color : red ; }", "css")
    'a{color:red}'
    """
    try:
        func = _FUNCTIONS[kind]
    except KeyError:
        raise ValueError(f"unknown kind {kind!r}, expected 'html', 'css' or 'js'") from None
    return func(src, **options)


def _write_atomic(dest: Path, data: bytes, mode: int) -> None:
    """Writes ``data`` to ``dest`` through a fresh private temp file, with ``mode``."""
    fd, name = tempfile.mkstemp(dir=dest.parent, prefix=dest.name + ".", suffix=".korpress-tmp")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        os.chmod(name, mode)
        os.replace(name, dest)
    except BaseException:
        if os.path.lexists(name):
            os.unlink(name)
        raise


def minify_file(
    path: PathLike,
    out: PathLike | None = None,
    *,
    kind: Kind | None = None,
    **options: Any,
) -> tuple[int, int]:
    """Minifies a UTF-8 file and writes the result to disk.

    ``path`` is the file to read. ``out`` is where to write the result. If you
    leave it out, the file is overwritten in place. Missing folders in ``out``
    are created. ``kind`` (``"html"``, ``"css"`` or ``"js"``) is guessed from
    the extension with :func:`kind_of` unless you give it. If it cannot be
    guessed, ``ValueError`` is raised. Extra keyword options go to the
    minifier of that kind, as in :func:`minify`.

    Returns ``(size_before, size_after)``, both in bytes.

    The result is written to a new temporary file in the destination folder
    and then moved into place, so a failure never truncates or corrupts the
    destination. The new file keeps the permissions of the file it replaces
    (or of ``path`` for a new destination). If the destination is a symlink,
    its target is replaced and the symlink stays.
    """
    src_path = Path(path)
    kind = kind or kind_of(src_path)
    if kind is None:
        raise ValueError(f"cannot guess the type of {src_path}, pass kind=")
    raw = src_path.read_bytes()
    result = minify(raw.decode("utf-8-sig"), kind, **options)
    data = result.encode("utf-8")
    dest = Path(out) if out is not None else src_path
    if dest.is_symlink():
        dest = dest.resolve()
    dest.parent.mkdir(parents=True, exist_ok=True)
    mode = stat.S_IMODE((dest if dest.exists() else src_path).stat().st_mode)
    _write_atomic(dest, data, mode)
    return len(raw), len(data)
