"""Security regression tests from the /cybedefend audit.

Each test asserts a guarantee that an earlier version broke: it failed before
its fix and must keep passing.
"""

import os

import pytest

import korpress
from korpress.cli import main


@pytest.mark.parametrize(
    "src",
    [
        "<<!-- note -->script>alert(1)</script>",
        "<p><<!-- a --><!-- b -->img src=x onerror=alert(1)></p>",
    ],
)
def test_security_comment_removal_never_turns_text_into_a_tag(src):
    """A `<` that the browser reads as text stays text once the comment after it is removed."""
    out = korpress.minify_html(src).lower()
    assert "<script" not in out and "<img" not in out, out


def _link(link, target):
    """Creates a symlink, or skips the test where the system does not allow one."""
    try:
        os.symlink(target, link)
    except (OSError, NotImplementedError):
        pytest.skip("symlinks are not available here")


def test_security_folder_mode_never_reads_or_writes_outside_the_input_folder(tmp_path):
    """A symlink in the input folder that points outside it is skipped, as --copy already does."""
    secret = tmp_path / "outside" / "notes.txt"
    secret.parent.mkdir()
    secret.write_text("api_token = not-a-real-token-1234\n")
    site = tmp_path / "site"
    site.mkdir()
    (site / "app.css").write_text("a { color : red ; }")
    _link(site / "leak.css", secret)

    assert main([str(site), "-o", str(tmp_path / "dist"), "-q"]) == 0
    leaked = tmp_path / "dist" / "leak.css"
    assert not leaked.exists() or "not-a-real-token" not in leaked.read_text(), "outside file copied into the output"

    assert main([str(site), "--in-place", "-q"]) == 0
    assert secret.read_text() == "api_token = not-a-real-token-1234\n", "file outside the folder was rewritten"
