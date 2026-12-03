class KorpressError(ValueError):
    """Raised when a source cannot be minified safely."""

    line: int
    column: int

__version__: str

def minify_html(
    src: str,
    *,
    collapse_whitespace: bool = True,
    remove_comments: bool = True,
    minify_css: bool = True,
    minify_js: bool = True,
) -> str: ...
def minify_css(src: str, *, keep_important_comments: bool = True) -> str: ...
def minify_js(
    src: str,
    *,
    keep_important_comments: bool = True,
    drop_final_semicolon: bool = False,
) -> str: ...
