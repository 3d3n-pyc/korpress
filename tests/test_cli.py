import os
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
    """`--version` and `korpress.__version__` give the package's version, e.g. 0.1.0a1."""
    from importlib.metadata import version

    import korpress

    assert korpress.__version__ == version("korpress")
    r = run("--version")
    assert r.returncode == 0 and r.stdout.strip() == f"korpress {version('korpress')}"


def test_existing_tmp_name_is_kept(tmp_path):
    f = tmp_path / "a.js"
    f.write_text("var a = 1 ;")
    old = tmp_path / "a.js.korpress-tmp"
    old.write_text("precious")
    assert run("-q", "-i", str(f)).returncode == 0
    assert old.read_text() == "precious"
    assert f.read_text() == "var a=1;"
    assert sorted(p.name for p in tmp_path.iterdir()) == ["a.js", "a.js.korpress-tmp"]


@pytest.mark.parametrize("mode", [0o750, 0o600])
def test_mode_kept_in_place_and_on_copy(tmp_path, mode):
    f = tmp_path / "a.js"
    f.write_text("var a = 1 ;")
    f.chmod(mode)
    assert run("-q", "-i", str(f)).returncode == 0
    assert f.stat().st_mode & 0o777 == mode
    o = tmp_path / "new.js"
    assert run("-q", str(f), "-o", str(o)).returncode == 0
    assert o.stat().st_mode & 0o777 == mode


def test_in_place_on_symlink_keeps_link(tmp_path):
    real = tmp_path / "real.js"
    real.write_text("var a = 1 ;")
    link = tmp_path / "link.js"
    link.symlink_to(real)
    assert run("-q", "-i", str(link)).returncode == 0
    assert link.is_symlink()
    assert real.read_text() == "var a=1;"


def test_copy_skips_symlink_outside_tree(tmp_path):
    secret = tmp_path / "secret.txt"
    secret.write_text("secret")
    src = tmp_path / "src"
    src.mkdir()
    (src / "ok.txt").write_text("ok")
    (src / "leak.txt").symlink_to(secret)
    r = run("-q", str(src), "-o", str(tmp_path / "out"), "--copy")
    assert r.returncode == 0
    assert (tmp_path / "out" / "ok.txt").read_text() == "ok"
    assert not (tmp_path / "out" / "leak.txt").exists()
    assert "symlink" in r.stderr


def test_stdin_bad_output_is_one_line(tmp_path):
    r = run("-t", "js", "-o", str(tmp_path), stdin="var a = 1;")
    assert r.returncode == 1
    assert "Traceback" not in r.stderr
    assert r.stderr.startswith("korpress: <stdin>:")


def test_unreadable_file_keeps_going(tmp_path):
    (tmp_path / "a.js").write_text("var a = 1 ;")
    bad = tmp_path / "b.js"
    bad.write_text("var b = 1 ;")
    bad.chmod(0)
    r = run("-q", str(tmp_path), "-o", str(tmp_path / "out"))
    bad.chmod(0o644)
    if r.stderr.count("b.js") == 0:
        pytest.skip("running as a user that can read anything")
    assert r.returncode == 1
    assert "Traceback" not in r.stderr
    assert (tmp_path / "out" / "a.js").read_text() == "var a=1;"


def test_folder_mode_minifies_symlink_inside_tree(tmp_path):
    """A symlink to a file inside the same folder is still minified."""
    if not hasattr(os, "symlink"):
        pytest.skip("no symlink support")
    src = tmp_path / "src"
    src.mkdir()
    (src / "real.css").write_text("a { color : red ; }")
    try:
        (src / "link.css").symlink_to(src / "real.css")
    except OSError:
        pytest.skip("cannot create symlinks")
    out = tmp_path / "out"
    assert run("-q", str(src), "-o", str(out)).returncode == 0
    assert (out / "link.css").read_text() == "a{color:red}"
