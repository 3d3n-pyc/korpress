"""Every ```python block in README.md and docs/ runs in a temp directory.

Blocks of one page run in order and share their names, like a session. When a
statement shows its result in a comment (`# 'x'` after or under an expression,
`# text` after a `print(...)`, or `# SomeError: message`), the result is
compared with it. Bash and console blocks are not run.
"""

from __future__ import annotations

import ast
import contextlib
import io
import re
from pathlib import Path

import pytest

import korpress

ROOT = Path(__file__).parent.parent
PAGES = [ROOT / "README.md", *sorted((ROOT / "docs").rglob("*.md"))]
BLOCK = re.compile(r"^( *)```python\n(.*?)^\1```", re.S | re.M)
ERROR = re.compile(r"^(\w+): (.*)$")

# (page name, text found in the block, reason): these blocks are not run.
SKIPPED = [
    ("index.md", "app.css", "needs an app.css file the page does not create"),
    ("korvex.md", "def build", "elided body ('...'), shown as an outline"),
    ("korvex.md", "from korvex", "needs Korvex and a build/static folder"),
    ("html.md", "    *,", "signature outline, not runnable code"),
    ("tutorial.md", 'minify_file("style', "needs files shown in text blocks"),
    ("tutorial.md", 'Path("site")', "needs the site/ tree shown in text blocks"),
    ("limits.md", "const el = <p>", "documents a failing input with a bare comment"),
]


def blocks(page: Path) -> list[str]:
    """Return the Python blocks of a page, in order."""
    return [m.group(2) for m in BLOCK.finditer(page.read_text())]


def skip_reason(page: Path, code: str) -> str | None:
    """Return why a block is skipped, or None when it must run."""
    for name, text, reason in SKIPPED:
        if page.name == name and text in code:
            return reason
    return None


def expected(lines: list[str], stmt: ast.stmt) -> str | None:
    """Return the comment showing a statement's result, if there is one."""
    end = stmt.end_lineno or stmt.lineno
    tail = lines[end - 1][stmt.end_col_offset or 0 :].strip()
    if tail.startswith("#"):
        return tail[1:].strip()
    if end < len(lines) and lines[end].strip().startswith("#"):
        return lines[end].strip()[1:].strip()
    return None


def check(stmt: ast.stmt, want: str, ns: dict) -> None:
    """Run an expression statement and compare it with its comment."""
    assert isinstance(stmt, ast.Expr)
    code = compile(ast.Expression(stmt.value), "<doc>", "eval")
    is_print = isinstance(stmt.value, ast.Call) and getattr(stmt.value.func, "id", "") == "print"
    out = io.StringIO()
    error = ERROR.match(want)
    try:
        with contextlib.redirect_stdout(out):
            value = eval(code, ns)  # noqa: S307
    except Exception as exc:
        assert error, f"unexpected {exc!r}"
        assert (type(exc).__name__, str(exc)) == error.groups()
        return
    assert not (error and error.group(1).endswith("Error")), f"no error raised, wanted {want}"
    got = out.getvalue().rstrip("\n") if is_print else repr(value)
    assert got == want


def run_block(code: str, ns: dict) -> None:
    """Run a block statement by statement, checking the results it shows."""
    lines = code.splitlines()
    for stmt in ast.parse(code).body:
        want = expected(lines, stmt) if isinstance(stmt, ast.Expr) else None
        if want is None:
            exec(compile(ast.Module([stmt], []), "<doc>", "exec"), ns)  # noqa: S102
        else:
            check(stmt, want, ns)


@pytest.mark.parametrize("page", PAGES, ids=lambda p: str(p.relative_to(ROOT)))
def test_page_blocks_run(page: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """The blocks of a page run, and the results they show are right."""
    monkeypatch.chdir(tmp_path)
    ns: dict = {"korpress": korpress}
    for i, code in enumerate(blocks(page), 1):
        if skip_reason(page, code):
            continue
        try:
            run_block(code, ns)
        except Exception as exc:
            raise AssertionError(f"{page.name} block {i}: {exc!r}\n{code}") from exc
