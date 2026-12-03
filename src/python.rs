//! Python bridge (`PyO3`). Built only with `--features python` (maturin does it).
#![allow(clippy::doc_markdown)] // docstrings are read by Python users, not rustdoc

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::{Error, css, html, js};

create_exception!(
    korpress,
    KorpressError,
    PyValueError,
    "Raised when a source cannot be minified safely.\n\
\n\
    The source is left untouched: nothing is returned. Today only\n\
    `minify_js` raises it, for an unterminated string, template, regular\n\
    expression or block comment.\n\
\n\
    Attributes:\n\
        line: 1-based line where the problem starts.\n\
        column: 1-based column where the problem starts.\n\
\n\
    Example:\n\
        >>> import korpress\n\
        >>> try:\n\
        ...     korpress.minify_js('var a = \"oops;')\n\
        ... except korpress.KorpressError as err:\n\
        ...     print(err.line, err.column)\n\
        1 9\n\
    "
);

fn to_py_err(py: Python<'_>, e: &Error) -> PyErr {
    let err = KorpressError::new_err(e.to_string());
    let value = err.value(py);
    let _ = value.setattr("line", e.line);
    let _ = value.setattr("column", e.column);
    err
}

/// Minify an HTML document or fragment.
///
/// Inline `<style>` and `<script>` blocks and `style=""` attributes are
/// minified too, with the CSS and JavaScript minifiers.
///
/// Args:
///     src: The HTML source.
///     collapse_whitespace: Collapse runs of whitespace between tags.
///     remove_comments: Remove `<!-- -->` comments (conditional comments
///         are kept).
///     minify_css: Minify inline CSS.
///     minify_js: Minify inline JavaScript.
///
/// Returns:
///     The minified HTML.
///
/// Raises:
///     KorpressError: Never today. Inline scripts that cannot be minified
///         are left as they are.
///
/// Example:
///     >>> import korpress
///     >>> korpress.minify_html("<p>  hi  </p> <!-- note -->")
///     '<p>hi</p>'
///
/// Never changed: the content of `<pre>`, `<textarea>` and `<script>`
/// blocks of unknown type.
#[pyfunction]
#[allow(clippy::fn_params_excessive_bools)]
#[pyo3(signature = (src, *, collapse_whitespace=true, remove_comments=true, minify_css=true, minify_js=true))]
fn minify_html(
    py: Python<'_>,
    src: &str,
    collapse_whitespace: bool,
    remove_comments: bool,
    minify_css: bool,
    minify_js: bool,
) -> String {
    let opts = html::Options {
        collapse_whitespace,
        remove_comments,
        minify_css,
        minify_js,
    };
    py.detach(|| html::minify(src, &opts))
}

/// Minify a CSS stylesheet.
///
/// Args:
///     src: The CSS source.
///     keep_important_comments: Keep `/*! ... */` comments (licenses).
///
/// Returns:
///     The minified CSS.
///
/// Raises:
///     KorpressError: Never today. Malformed CSS is passed through.
///
/// Example:
///     >>> import korpress
///     >>> korpress.minify_css("a { color : red ; }")
///     'a{color:red}'
///
/// Never changed: strings, `url()` contents and the meaning of the rules.
#[pyfunction]
#[pyo3(signature = (src, *, keep_important_comments=true))]
fn minify_css(py: Python<'_>, src: &str, keep_important_comments: bool) -> String {
    let opts = css::Options {
        keep_important_comments,
    };
    py.detach(|| css::minify_with(src, &opts))
}

/// Minify JavaScript by removing whitespace and comments.
///
/// Names are not renamed and code is not rewritten.
///
/// Args:
///     src: The JavaScript source.
///     keep_important_comments: Keep `/*! ... */` comments (licenses).
///     drop_final_semicolon: Remove the semicolon ending the output.
///
/// Returns:
///     The minified JavaScript.
///
/// Raises:
///     KorpressError: The source has an unterminated string, template,
///         regular expression or comment. `.line` and `.column` give
///         the position.
///
/// Example:
///     >>> import korpress
///     >>> korpress.minify_js("var a = 1 ;  var b = 2 ;")
///     'var a=1;var b=2;'
///
/// Never changed: identifiers, string, template and regex contents, and
/// the meaning of automatic semicolon insertion.
#[pyfunction]
#[pyo3(signature = (src, *, keep_important_comments=true, drop_final_semicolon=false))]
fn minify_js(
    py: Python<'_>,
    src: &str,
    keep_important_comments: bool,
    drop_final_semicolon: bool,
) -> PyResult<String> {
    let opts = js::Options {
        keep_important_comments,
        drop_final_semicolon,
    };
    py.detach(|| js::minify_with(src, &opts))
        .map_err(|e| to_py_err(py, &e))
}

#[pymodule]
#[allow(clippy::used_underscore_items)]
fn _korpress(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(minify_html, m)?)?;
    m.add_function(wrap_pyfunction!(minify_css, m)?)?;
    m.add_function(wrap_pyfunction!(minify_js, m)?)?;
    m.add("KorpressError", m.py().get_type::<KorpressError>())?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
