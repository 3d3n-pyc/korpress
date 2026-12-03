import subprocess
import sys

import pytest

from korpress.cli import main


def run(*args, stdin=None):
    return subprocess.run(
        [sys.executable, "-m", "korpress", *args],
        input=stdin,
        capture_output=True,
        text=True,
    )


@pytest.fixture
def site(tmp_path):
    root = tmp_path / "site"
    (root / "css").mkdir(parents=True)
    (root / "node_modules" / "x").mkdir(parents=True)
    (root / "index.html").write_text("<div>\n <p> hi </p>\n</div>")
    (root / "css" / "a.css").write_text("a { color : red }")
    (root / "app.js").write_text("var a = 1 ;")
    (root / "vendor.min.js").write_text("var   b = 2 ;")
    (root / "logo.txt").write_text("keep me")
    (root / "node_modules" / "x" / "i.js").write_text("var   c = 3 ;")
    return root


def test_single_file_to_stdout(site):
    r = run(str(site / "app.js"))
    assert r.returncode == 0
    assert r.stdout == "var a=1;"
    assert r.stderr == ""


def test_stdin(tmp_path):
    r = run("-t", "css", stdin="a { b : c }")
    assert (r.returncode, r.stdout) == (0, "a{b:c}")
    assert run(stdin="x").returncode == 2  # needs --type


def test_directory(site, tmp_path):
    out = tmp_path / "dist"
    r = run(str(site), "-o", str(out), "--copy")
    assert r.returncode == 0, r.stderr
    assert (out / "index.html").read_text() == "<div><p>hi</p></div>"
    assert (out / "css" / "a.css").read_text() == "a{color:red}"
    assert (out / "app.js").read_text() == "var a=1;"
    # .min files and other files are copied untouched, node_modules is skipped
    assert (out / "vendor.min.js").read_text() == "var   b = 2 ;"
    assert (out / "logo.txt").read_text() == "keep me"
    assert not (out / "node_modules").exists()
    assert "total: 3 files" in r.stderr


def test_directory_without_copy(site, tmp_path):
    out = tmp_path / "dist"
    assert run(str(site), "-o", str(out)).returncode == 0
    assert not (out / "logo.txt").exists()
    assert not (out / "vendor.min.js").exists()


def test_in_place(site):
    r = run(str(site / "css" / "a.css"), "-i", "-q")
    assert r.returncode == 0
    assert (site / "css" / "a.css").read_text() == "a{color:red}"
    assert r.stderr == ""


def test_output_file_and_dir(site, tmp_path):
    out = tmp_path / "o.js"
    assert run(str(site / "app.js"), "-o", str(out)).returncode == 0
    assert out.read_text() == "var a=1;"
    d = tmp_path / "dd"
    d.mkdir()
    assert run(str(site / "app.js"), "-o", str(d)).returncode == 0
    assert (d / "app.js").read_text() == "var a=1;"


def test_errors_do_not_stop_the_batch(site, tmp_path):
    (site / "broken.js").write_text("var a = 'oops")
    out = tmp_path / "dist"
    r = run(str(site), "-o", str(out))
    assert r.returncode == 1
    assert "broken.js" in r.stderr and "unterminated string" in r.stderr
    assert (out / "app.js").exists()
    assert not (out / "broken.js").exists()


def test_usage_errors(site, tmp_path):
    assert run(str(site)).returncode == 2  # directory needs -o or -i
    assert run(str(site / "missing.css")).returncode == 2
    assert run(str(site), "-o", str(site)).returncode == 2
    assert run(str(site / "app.js"), "-i", "-o", "x").returncode == 2
    assert run(str(site / "logo.txt")).returncode == 2  # unknown type


def test_html_flags(tmp_path):
    f = tmp_path / "a.html"
    f.write_text("<p>a<!-- c --></p><style> a { b : c } </style>")
    assert run(str(f)).stdout == "<p>a</p><style>a{b:c}</style>"
    assert run(str(f), "--keep-comments").stdout == "<p>a<!-- c --></p><style>a{b:c}</style>"
    assert run(str(f), "--no-css").stdout == "<p>a</p><style> a { b : c } </style>"


def test_strip_license(tmp_path):
    f = tmp_path / "a.js"
    f.write_text("/*! MIT */\nvar a = 1;")
    assert run(str(f)).stdout == "/*! MIT */\nvar a=1;"
    assert run(str(f), "--strip-license").stdout == "var a=1;"


def test_main_is_callable(capsys, tmp_path):
    f = tmp_path / "a.css"
    f.write_text("a { b : c }")
    assert main([str(f)]) == 0
    assert capsys.readouterr().out == "a{b:c}"


def test_version():
    r = run("--version")
    assert r.returncode == 0 and r.stdout.startswith("korpress 0.1.0")
