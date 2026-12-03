class KorpressError(ValueError):
    """Raised when a source cannot be minified safely.

    The source is left untouched: nothing is returned. Today only
    `minify_js` raises it, for an unterminated string, template, regular
    expression or block comment.

    Attributes:
        line: 1-based line where the problem starts.
        column: 1-based column where the problem starts.

    Example:
        >>> import korpress
        >>> try:
        ...     korpress.minify_js('var a = "oops;')
        ... except korpress.KorpressError as err:
        ...     print(err.line, err.column)
        1 9
    """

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
) -> str:
    """Minify an HTML document or fragment.

    Inline `<style>` and `<script>` blocks and `style=""` attributes are
    minified too, with the CSS and JavaScript minifiers.

    Args:
        src: The HTML source.
        collapse_whitespace: Collapse runs of whitespace between tags.
        remove_comments: Remove `<!-- -->` comments (conditional comments
            are kept).
        minify_css: Minify inline CSS.
        minify_js: Minify inline JavaScript.

    Returns:
        The minified HTML.

    Raises:
        KorpressError: Never today. Inline scripts that cannot be minified
            are left as they are.

    Example:
        >>> import korpress
        >>> korpress.minify_html("<p>  hi  </p> <!-- note -->")
        '<p>hi</p>'

    Never changed: the content of `<pre>`, `<textarea>` and `<script>`
    blocks of unknown type.
    """

def minify_css(src: str, *, keep_important_comments: bool = True) -> str:
    """Minify a CSS stylesheet.

    Args:
        src: The CSS source.
        keep_important_comments: Keep `/*! ... */` comments (licenses).

    Returns:
        The minified CSS.

    Raises:
        KorpressError: Never today. Malformed CSS is passed through.

    Example:
        >>> import korpress
        >>> korpress.minify_css("a { color : red ; }")
        'a{color:red}'

    Never changed: strings, `url()` contents and the meaning of the rules.
    """

def minify_js(
    src: str,
    *,
    keep_important_comments: bool = True,
    drop_final_semicolon: bool = False,
) -> str:
    """Minify JavaScript by removing whitespace and comments.

    Names are not renamed and code is not rewritten.

    Args:
        src: The JavaScript source.
        keep_important_comments: Keep `/*! ... */` comments (licenses).
        drop_final_semicolon: Remove the semicolon ending the output.

    Returns:
        The minified JavaScript.

    Raises:
        KorpressError: The source has an unterminated string, template,
            regular expression or comment. `.line` and `.column` give
            the position.

    Example:
        >>> import korpress
        >>> korpress.minify_js("var a = 1 ;  var b = 2 ;")
        'var a=1;var b=2;'

    Never changed: identifiers, string, template and regex contents, and
    the meaning of automatic semicolon insertion.
    """
