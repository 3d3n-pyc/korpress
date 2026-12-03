"""The agent skill stays true: both copies are identical, its Python examples
run (and match the outputs they show), and the packaged copy is readable."""

from __future__ import annotations

from importlib.resources import files
from pathlib import Path

import pytest
from test_docs_snippets import blocks, run_block

import korpress

SKILL = Path(__file__).parent.parent / ".agents" / "skills" / "korpress" / "SKILL.md"
PACKAGED = Path(__file__).parent.parent / "python" / "korpress" / "_skill" / "SKILL.md"


def test_copies_are_identical() -> None:
    """The repository copy and the packaged copy have the same bytes."""
    assert SKILL.read_bytes() == PACKAGED.read_bytes()


def test_packaged_copy_is_a_resource() -> None:
    """The installed package serves the skill, same as the repository copy."""
    res = files("korpress") / "_skill" / "SKILL.md"
    assert res.read_bytes() == SKILL.read_bytes()


def test_examples_run(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Every Python example of the skill runs in a temp directory."""
    monkeypatch.chdir(tmp_path)
    ns: dict = {"korpress": korpress}
    for code in blocks(SKILL):
        run_block(code, ns)
