import pytest

import korpress


def test_css():
    assert korpress.minify_css("a { color : red ; margin : 0px }") == "a{color:red;margin:0}"


def test_css_license_comments():
    src = "/*! MIT */ a { b : c }"
    assert korpress.minify_css(src) == "/*! MIT */a{b:c}"
    assert korpress.minify_css(src, keep_important_comments=False) == "a{b:c}"


def test_js():
    assert korpress.minify_js("var a = 1 ; // hi\nvar b = a + 1") == "var a=1;var b=a+1"


def test_js_keeps_asi_breaks():
    assert korpress.minify_js("a = b\n++c") == "a=b\n++c"
    assert korpress.minify_js("return\n1") == "return\n1"


def test_js_drop_final_semicolon():
    assert korpress.minify_js("a();") == "a();"
    assert korpress.minify_js("a();", drop_final_semicolon=True) == "a()"


@pytest.mark.parametrize(
    "src, message",
    [
        ("var a = 'oops", "unterminated string"),
        ("/* never closed", "unterminated comment"),
        ("a = `never closed", "unterminated template"),
        ("a = /never closed", "unterminated regular expression"),
    ],
)
def test_js_errors(src, message):
    with pytest.raises(korpress.KorpressError, match=message):
        korpress.minify_js(src)


def test_js_error_position():
    with pytest.raises(korpress.KorpressError) as info:
        korpress.minify_js("var a = 1;\nvar b = 'x")
    assert (info.value.line, info.value.column) == (2, 9)
    assert isinstance(info.value, ValueError)


def test_html():
    assert korpress.minify_html("<div>\n  <p> Hello  <b>you</b> </p>\n</div>") == "<div><p>Hello <b>you</b></p></div>"


def test_html_inline_code():
    src = "<style> a { color : red } </style><script> var a = 1 ; </script><p style=' margin : 0px '>x</p>"
    assert korpress.minify_html(src) == "<style>a{color:red}</style><script>var a=1</script><p style=margin:0>x</p>"
    assert korpress.minify_html(src, minify_css=False, minify_js=False).startswith(
        "<style> a { color : red } </style><script> var a = 1 ; </script>"
    )


def test_html_options():
    src = "<p>a<!-- c -->  b</p>"
    assert korpress.minify_html(src) == "<p>a b</p>"
    assert korpress.minify_html(src, remove_comments=False) == "<p>a<!-- c --> b</p>"
    assert korpress.minify_html(src, collapse_whitespace=False) == "<p>a  b</p>"


def test_html_leaves_broken_script_alone():
    assert korpress.minify_html("<script>var a = 'oops</script>") == "<script>var a = 'oops</script>"


def test_generic_minify():
    assert korpress.minify("a { b : c }", "css") == "a{b:c}"
    assert korpress.minify("<p> a </p>", "html") == "<p>a</p>"
    with pytest.raises(ValueError, match="unknown kind"):
        korpress.minify("x", "php")  # pyright: ignore[reportArgumentType]  # an unknown kind on purpose


def test_kind_of():
    assert korpress.kind_of("a/b.HTML") == "html"
    assert korpress.kind_of("x.mjs") == "js"
    assert korpress.kind_of("x.txt") is None


def test_unicode_round_trip():
    assert korpress.minify_css(".é > .ü { content : 'é😀' }") == ".é>.ü{content:'é😀'}"
    assert korpress.minify_js("var é = '😀' ;") == "var é='😀';"
    assert korpress.minify_html("<p>  é  😀  </p>") == "<p>é 😀</p>"


def test_minify_file(tmp_path):
    src = tmp_path / "a.css"
    src.write_text("a { color : red }\n", encoding="utf-8")
    before, after = korpress.minify_file(src, tmp_path / "out" / "a.min.css")
    assert (tmp_path / "out" / "a.min.css").read_text() == "a{color:red}"
    assert (before, after) == (18, 12)
    assert src.read_text() == "a { color : red }\n"  # untouched


def test_minify_file_in_place_and_failure_keeps_file(tmp_path):
    good = tmp_path / "a.js"
    good.write_text("var a = 1 ;")
    korpress.minify_file(good)
    assert good.read_text() == "var a=1;"

    bad = tmp_path / "b.js"
    bad.write_text("var a = 'oops")
    with pytest.raises(korpress.KorpressError):
        korpress.minify_file(bad)
    assert bad.read_text() == "var a = 'oops"
    assert not list(tmp_path.glob("*.korpress-tmp"))


def test_minify_file_needs_a_kind(tmp_path):
    f = tmp_path / "notes.txt"
    f.write_text("x")
    with pytest.raises(ValueError, match="cannot guess"):
        korpress.minify_file(f)
    assert korpress.minify_file(f, kind="css")[0] == 1


def test_bom_is_dropped(tmp_path):
    f = tmp_path / "a.css"
    f.write_bytes(b"\xef\xbb\xbfa { b : c }")
    korpress.minify_file(f)
    assert f.read_bytes() == b"a{b:c}"
